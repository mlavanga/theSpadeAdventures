# TheSpade Adventures — Implementation Plan and Dynamic Workflow

> **Status:** in execution since 2026-12-23. **Amended on 2026-12-23: the base game comes first (§0).** The state of the work is
> in `docs/STATUS.md`. Written 2026-12-23 from `videogame_specs.md`.
> **Executor:** one Claude Code session on Opus at max effort (the orchestrator), driving a swarm of
> Opus max-effort agents through the Workflow tool (§8). The launch query is in §12.

## 0. Amendment 1: the base game first (23 December 2026, late evening)

The owner decided after the first experiments:

1. A **smaller but complete game comes first**, the *base game*. Target: 24 December 2026, 18:00.
2. It must **run on several platforms**, not only in Chrome on this laptop.
3. It is the **base on which the full game is built**, not a throw-away version.
4. The dynamic workflow stays, and the work goes on without stopping.

For the base game this section wins wherever a later one says something else. The later sections remain the target for the
full game. The requirements in `videogame_specs.md` are unchanged, and the base game answers every one of them (§0.2).

### 0.1 Content

| Topic | Base game | Full game, on top of it (§9) |
|---|---|---|
| World | One area of 280 m × 280 m: a village, three places with one ancient seed each, la Grande Ceiba in the middle | 1 km × 1 km, loaded in pieces while playing; water |
| Movement | All of §5.7 and §5.8: pointer or trackpad, running, climbing, leaping, swinging from vine to vine, dodging | Key remapping, gamepad, way-finding over long distances |
| Heroes | All four with their own look, 8 weapons, 8 superpowers | Finer effects and animation, power ranks, balance simulation |
| Enemies | One per family: Ragno Tessitore, Drone Segatore, Troll di Fango. Random ambushes, three difficulties, Facile preset | Three more required kinds, three planned kinds, three bosses |
| Story | Three seeds, the heart of the forest, an ending; altars; levels 1 to 20 | People of the village, dialogue, tutorial, healing items |
| Screens | Title, menu, choice of hero and difficulty, options, superpowers, controls, credits, pause, defeat, ending | Map, character sheet, comfort options |
| Picture | WebGL2 with our own lean shaders; adapts from weak to strong machines by itself | WebGPU bundle, tiers T2 and T3 |
| Sound | Living forest, effects and quiet music, all synthesised | Richer music and variety |
| Saving | One slot in SQLite or JSON, settings, configuration file, server for the home network over HTTP | Self-signed HTTPS |

### 0.2 How the base game answers the requirements

| ID (§3) | In the base game | Proof |
|---|---|---|
| P1 | `thespade-server` serves the game to every device in the network | The page opened through the network address |
| P2 | The verdict of §4.2 stands; console flow of screens; a desktop program as the alternative | Play-through, pictures |
| P3 | SQLite or JSON with exactly one slot, `config/thespade.toml` | Storage and interface tests; save, restart, continue |
| P4 | Pointer or trackpad, Enter, Tab, Shift; list of superpowers in the menu and in `GUIDA.md` | Input tests in three browsers |
| P5 | §0.3 | §0.3 |
| P6 | Lean shaders; resolution and reach of detail follow the measured speed | Budgets of §6.9 in Chrome on this laptop |
| P7 | Rust everywhere | The workspace |
| S1 | Free roaming, levels, three seeds, an ending | Play-through |
| S2, S3 | Four heroes, two weapons and two superpowers each | One test per weapon and power, one start per hero |
| S4 | Platforms and vines from tree to tree | Route test from the village to every seed and to the Ceiba |
| S5 | Monster, robot and troll attack at random; Facile, Medio, Difficile | Statistical tests per difficulty |
| S6 | Fluid movement in the whole area, 60 steps a second | Endurance tests, frame times |
| S7 | Italian throughout; realism within the limits of §5.1 | Language check, pictures against §7.2 |
| X1, X2 | Opus agents at max effort build in workflows; nobody reviews their own part | Transcripts, `docs/STATUS.md` |

### 0.3 Platforms

| Platform | How the game runs there | What this laptop can prove |
|---|---|---|
| Linux with Chrome, Brave, Firefox | In the browser | Play-through and frame rate in all three |
| Windows and macOS with Chrome, Edge, Brave, Firefox | In the browser, the same files, from any server in the network | The same browser engines on Linux. Not started on these systems |
| Safari 16.4 or newer | In the browser | Nothing beyond the checks at the start of the page: there is no Safari here |
| Linux | Desktop program and server | Built, started, played |
| Windows 10 and 11 | Desktop program and server | Cross-built, and they need no library that Windows lacks. Not started: there is no Windows here |
| macOS | Desktop program and server | Type-checked. A Mac builds them with the same command, or the CI file does once the owner puts the repository on a host |

Rules that follow for every part:

1. One command per task on every system: `cargo xtask …`. No shell scripts, no Unix-only calls, no fixed path separators, file
   names in lower case.
2. `cargo xtask platforms` type-checks game and server for Windows and macOS. It runs after every integration, in a build folder
   of its own (`target/cross`), because it would block all other builds otherwise.
3. Keys are read by position, not by letter. Q and E cast the two powers as well as Tab and Shift, because pressing Shift five
   times opens a dialog on Windows.
4. Nothing may assume this laptop's graphics chip, screen or pixel density. Stronger machines get a better picture by
   themselves, weaker ones a simpler one.
5. Reports say for every platform whether the game was *played*, only *built* or only *checked* there. Nothing else counts.

### 0.4 A base, not a throw-away version

1. The base game keeps the crates, the ownership, the dependency rules and the contracts of §6. It is simplified by number and by
   data, never by a shortcut that the full game would have to tear out.
2. Content is data in `assets/data/`: heroes, weapons, powers, enemies, ambushes, places, difficulty, quality. The next enemy is an
   entry, a model and a behaviour.
3. Nothing assumes one area, its size, three enemies or two platforms in view. The forest is built in cells around the camera; a
   test lays out 1 km × 1 km with the same code and proves its routes.
4. Saved games carry a version. A game saved in the base game must load in every later version, and a test keeps a sample of it.
5. The automated play-through of the base game stays as the safety net for every later milestone.
6. `docs/ARCHITECTURE.md` says where the next hero, enemy, power, place, screen and sound go in.

### 0.5 How it is built

| Stage | Content | Target on 24 December |
|---|---|---|
| B0 | Experiments closed, this amendment, shared groundwork in the repository, gates green, commit | 01:00 |
| B1 | Eleven parts built side by side, each reviewed once by somebody else and repaired | 07:30 |
| B2 | Everything joined: first playable version, automated play-through in Chrome | 09:30 |
| B3 | Improvement: play, judge, repair | 14:30 |
| B4 | Exit criteria of §9: platforms, speed, language, licences | 17:00 |
| B5 | Packages, player's guide, handover | 18:00 |

**Workflows.** `docs/workflow/thespade-base.js` builds the parts of B1, six at a time: owner, independent reviewer, and a repair when
the reviewer found something that blocks. `docs/workflow/thespade-milestone.js` (the script of §8.5) then runs B3 with
`{ milestone: "B" }`: improvement items, integration, evidence, judges, repair, at most two rounds. It has two more lenses,
`platforms` and `player-experience`. The orchestrator writes the shared groundwork and the composition root, joins the parts and
re-runs the gates itself. Everything else of §8 stays: Opus at max effort for every agent, no model override, strict ownership,
no git by agents.

**Time limits.** Two hours per part, half an hour per review, one hour per repair. A part is handed over at its limit even if
something is missing, and says so. Nobody makes an experiment, a measurement or a test that cannot change a decision.

**If time runs short**, this goes first, in this order: variety of sounds and music, the second judging round, decoration of the
places. Never: a requirement of the owner, saving, the platform checks, the independent review.

**After the handover** the work goes on with M2 without waiting. The version that was handed over stays available as tag `base` and
in `dist/`.

### 0.6 What the experiments of M0 changed

They ended on 23 December with S1 to S3, the collision experiment, the build checks and the assets finished. S4 to S7 are dropped: the
base game answers their questions by being built. S8 becomes one page, `docs/adr/ADR-001-base-game.md`. What counts for the design:

- The lean shaders hold 60 fps in Chrome on this laptop, even at 1920×1080; the engine's standard material reaches 21 to 36 fps.
- The engine alone needs 5 to 6 ms of the main thread per frame in the browser, plus 6 to 9 µs per draw call. So draw calls are
  the scarce resource, not pixels (§6.9).
- WebGL2 draws one shadow cascade, FXAA, SMAA, bloom and distance fog. TAA, volumetric fog, contact shadows and the atmosphere stop
  the renderer there and must never be requested.
- Collision with `parry3d` and a controller of our own costs 0.04 ms per step and gives the same result bit for bit in the browser
  and natively.
- In the browser the game listens to the page itself; every press reaches exactly one step of the simulation.

## 1. How to use this document

| Section | Content |
|---|---|
| **§0** | **Amendment 1: the base game, its platforms, its schedule. It wins over later sections for the base game** |
| §2–§3 | What is being built, and how every line of the spec is covered |
| §4 | Measured facts about this laptop and what they force |
| §5 | Game design (all in-game names and text are Italian) |
| §6 | Architecture, file ownership, budgets |
| §7 | Verification gates and definition of done |
| §8 | The dynamic workflow: roles, rules, script, concurrency, resume |
| §9 | Milestones with exit criteria: M0, the base game B, then M1–M7 on top of it |
| §10–§11 | Risks with pre-decided fallbacks; assumptions to override |
| §12 | How to launch |

Three rules govern changes during execution:

1. **Requirements** come from `videogame_specs.md`. The executor never changes them.
2. Numbers marked *(initial)* are targets. M0 measures and may amend them through an ADR in `docs/adr/`.
3. Tool and library choices marked *(default)* may be replaced in M0 by ADR when a spike disproves them.

## 2. Decisions at a glance

| Topic | Decision |
|---|---|
| Language | **Rust** for client, server and tooling, in one Cargo workspace (spec P7) |
| Engine | **Bevy 0.20.x**, pinned *(default)*. ECS, first-party rendering, animation, UI, input |
| Targets | One codebase, two ways to play: **browser** (WebAssembly, served on the network) and **native desktop** |
| Web graphics | Two WASM bundles: **WebGL2** (baseline) and **WebGPU** (enhanced), chosen at page load |
| Server | `thespade-server` (axum): static files + save API, HTTP and self-signed HTTPS |
| Save | **SQLite**, exactly one save slot; `config/thespade.toml` configures server, storage, game, graphics |
| World | A deterministic generator. The base game runs it at the start and builds the near forest while playing; for the full map it is baked offline (`cargo xtask bake`) and streamed in chunks |
| Assets | Procedural first, then pinned CC0 downloads with recorded licences. Nothing with unclear rights |
| Text | Italian only at launch; every string lives in `assets/i18n/it/*.ftl` |
| Adaptation | Boot probe → quality tier → in-game micro-benchmark → dynamic resolution; manual override |
| Tests | Unit, headless simulation, server contract, browser E2E, performance bench, screenshot review |
| Orchestration | The base game first (§0), then the milestones on top of it. Each runs as a workflow: plan → implement → review → fix → integrate → evidence → judge → repair |

Facts verified on 2026-12-23 that these decisions rest on:

- Bevy 0.20.0 was released on 2026-10-08. Its `Cargo.toml` declares `rust-version = "1.97.1"`, keeps `webgl2` as a
  default feature, and states that enabling `webgpu` "will override the `webgl2` feature" so such a build runs
  "only with WebGPU". Hence two bundles.
- Bevy 0.19 replaced the render graph with ECS schedules; 0.20 renamed picking events (`PointerPress`), deprecated
  `ui::widgets::Button` and `ui::Interaction`, and states that mesh shaders are not supported on web.
  **Engine knowledge from memory is likely stale. Read the pinned sources and migration guides first.**

## 3. Spec coverage

This table describes the full game. What the base game delivers for each line is in §0.2.

| ID | Spec requirement | How the plan answers it | Proven by | Milestone |
|---|---|---|---|---|
| P1 | Browser game served on the network | WASM client served by `thespade-server` on LAN, HTTP + HTTPS | E2E from a second origin (`https://<lan-ip>`) | M1 |
| P2 | Evaluate running locally given this laptop; console feel | §4.2 verdict: host here; play natively here for best fluidity; browser works on the low tier. Console flow in §5.11 | Bench on this laptop, browser and native | M0, M5 |
| P3 | Database + config file, one save | SQLite single-row slot, `config/thespade.toml`, REST API (§6.7) | Storage and API contract tests | M1, M5 |
| P4 | Move with trackpad or mouse; Enter = main action; Tab/Shift = powers; list of powers | Click-to-move scheme (§5.7); power list in §5.4 and in the in-game "Superpoteri" codex | Input E2E with synthetic pointer and key events | M3, M5 |
| P5 | Reusable repo, any OS | Rust + `cargo xtask` (no shell scripts), bundled SQLite, rustls; CI matrix for Linux, macOS, Windows | Clean-room container build, Windows `cargo check`, CI config | M6 |
| P6 | CGI-like, fluid, adapts to hardware | Quality tiers T0–T3, lean forest shaders, dynamic resolution (§6.4) | Bench budgets (§6.9), visual rubric (§7.2) | M2, M6 |
| P7 | Fast language (C++, Go or Rust) | Rust everywhere; no garbage collector in the frame loop | Workspace itself | M0 |
| S1 | RPG, one character explores a fantastic world | Levels, XP, quests, zones (§5.9–§5.10) | Full-path E2E | M5 |
| S2 | Choose among 4 characters, one plays | Character select; one hero per save | UI E2E | M4, M5 |
| S3 | 2 weapons and 2 magic skills per character | 8 weapons, 8 powers (§5.3–§5.4) | Rules tests + arena E2E per combination | M4 |
| S4 | Amazon forest, vines, tree-to-tree movement | Canopy traversal system (§5.8) | Vine-course E2E | M2, M3 |
| S5 | Random enemies: monsters, robots, trolls; easy (default), average, difficult | Encounter director, three families, three difficulties (§5.5–§5.6) | Seeded statistical tests, arena E2E | M4 |
| S6 | Free, stable, fluid movement in an open world | Chunk streaming, fixed 60 Hz simulation, kinematic controller | Fly-through bench: no frame over 100 ms | M2, M3 |
| S7 | Italian, extremely realistic | Italian-only strings with language QA; realism bounded as stated in §5.1 | Italian judge, visual rubric | M5, M6 |
| X1–X2 | Built and verified by Opus max-effort agents in a dynamic workflow | §8 | Workflow transcripts, `docs/STATUS.md` | all |

## 4. This laptop: measurements and consequences

### 4.1 Measured on 2026-12-23

| Item | Value |
|---|---|
| Machine | Dell Latitude 7310, Fedora Linux 44 (KDE Plasma, Wayland), kernel 7.0 |
| CPU | Intel Core i7-10610U, 4 cores / 8 threads, 15 W class |
| Memory | 16 GB RAM, 8 GB swap |
| GPU | Intel UHD Graphics (Comet Lake GT2), integrated. Mesa 26.0.7, Vulkan 1.4, OpenGL 4.6 |
| Display | 1920×1080 at 60 Hz; desktop scale 110 % (browser reports 1745×982 CSS px, DPR 1.1) |
| Disk | 228 GB free (NVMe) |
| Browsers | Chrome 155, Firefox 151, Brave 155 |
| Chrome graphics | WebGL2 hardware accelerated (ANGLE on OpenGL ES 3.2). **`navigator.gpu.requestAdapter()` returns `null`**: no WebGPU adapter by default. `chrome://gpu` lists Vulkan as disabled and applies the `msaa_is_slow` workaround for this GPU |
| WebGL2 limits | Max texture 16384; S3TC, BPTC, ASTC and ETC compressed textures; float colour buffers; `WEBGL_multi_draw`; parallel shader compile |
| Toolchain present | gcc/g++ 16, make, pkg-config, git 2.54, Node 22, npm 10, Python 3.14, Docker, Podman, gh |
| Toolchain missing | **Rust (rustc, cargo, rustup)**, wasm tools, clang, mold, and the `-devel` packages the engine needs |
| Privileges | Passwordless `sudo` confirmed by the user and by `sudo -n true` |
| Shell quirk | A shell hook fails on `cd` (`_auto_conda_activate: command not found`), so **`cd dir && command` silently skips the command**. Use absolute paths, `--manifest-path`, `npm --prefix`, `git -C` |

### 4.2 Verdict for spec P2 and P6

1. **Hosting here makes sense.** Serving is static files plus a tiny API; the load on this CPU is negligible.
   Rendering happens on each client's GPU, so stronger machines on the network get better graphics from the
   same server.
2. **Playing in the browser on this laptop means WebGL2 on an entry-level integrated GPU.** WebGL2 is therefore
   a first-class path, built and tuned first, and WebGPU is the enhancement for stronger clients.
3. **This GPU cannot hold 1080p at 60 fps with full PBR and dense foliage.** The design target on this machine is
   60 fps at a dynamic internal resolution of 720p or more, upscaled, with a lean forest shader (§6.4, §6.9).
4. **A native build makes sense on this laptop.** The same code on Vulkan runs multi-threaded and without browser
   overhead. Both builds come from one codebase, so shipping both costs little. Browser remains the primary deliverable.
5. **HTTPS is required on the LAN for the best path.** WebGPU and some other browser APIs exist only in secure
   contexts: `https://…` or `http://localhost`. The server therefore offers self-signed HTTPS next to HTTP (§6.6).
6. Chrome flags MSAA as slow on this GPU: tier T0 uses FXAA and resolution scaling, never MSAA.

### 4.3 Consequences for building with a swarm

- A cold engine build will take a long time on 4 cores (estimate: 10–20 minutes per target and profile; M0 measures it).
  All agents share one `target/` directory so dependencies compile once. Cargo's build lock then serialises
  compilation, which is what a 4-core CPU needs anyway.
- Game rules live in **pure Rust crates with no engine dependency** (§6.1). They compile and test in seconds, so most
  agents iterate quickly and only a few touch engine crates at once.
- At most **4 implementers run in parallel** (§8.6), six for the base game, because in M0 the agents hardly waited for each other's
  builds (0.1 hours in all). No fat LTO (memory); thin LTO for release only.
- Performance numbers are valid only when nothing else runs and the laptop is on AC power. Benchmarks therefore run
  in an exclusive step and record the power state.
- `target/` can exceed 50 GB across targets and profiles. Stop and report if free disk falls under 40 GB.

### 4.4 Toolchain to install in M0

| What | How |
|---|---|
| Rust stable (≥ 1.97.1, the engine's MSRV), `rustfmt`, `clippy`, target `wasm32-unknown-unknown` | `rustup`, pinned in `rust-toolchain.toml` |
| System packages | `sudo -n dnf install -y gcc-c++ clang mold binaryen alsa-lib-devel systemd-devel wayland-devel libxkbcommon-devel libX11-devel libXcursor-devel libXi-devel libXrandr-devel` — confirm the list against the pinned engine's Linux dependency notes |
| Web bundling | Trunk *(default)*, or `wasm-bindgen-cli` matching the lockfile version |
| Browser tests | `@playwright/test` in `e2e/`, using the installed Chrome (`channel: 'chrome'`); no browser download |
| Other platforms | `mingw64-gcc` for the Windows build (installed 2026-12-23), Rust targets `x86_64-pc-windows-gnu` and `aarch64-apple-darwin` |

Install nothing else system-wide. Go, Emscripten and Blender are not needed unless an M0 ADR says otherwise.

## 5. Game design

### 5.1 Pillars and the originality rule

1. **Flow through the canopy.** Swinging on vines and running along giant branches is the signature feeling.
2. **One hand on the pointer, one on three keys.** Pointer moves; Invio acts; Tab and Maiusc cast.
3. **Console presentation.** Title screen, menus, HUD, feedback and frame pacing as on a console.
4. **Fluid before pretty.** A steady frame rate outranks any single visual effect.

**Originality rule.** The spec names a film and an online game as references for *how movement and exploration feel*.
Only those feelings are borrowed: canopy traversal on vines and free third-person roaming of an open world.
No name, character, creature, place, artwork, music or distinctive visual signature of any existing film or game
may appear. All characters, enemies, places and story below are original. `cargo xtask ci` carries a denylist lint
for protected names, and the M7 audit checks this rule.

**Realism, stated honestly.** The target is physically based materials, natural light through a canopy, dense layered
vegetation, atmospheric haze and motion-captured-style animation. Photorealism at the level of current console
flagships is out of reach in a browser on integrated graphics. Tiers scale the picture up on stronger GPUs.

### 5.2 Premise

*Il Cuore della Foresta si sta spegnendo.* Logging machines, swamp trolls and corrupted beasts have overrun the great
forest. One of four guardians of *la Compagnia delle Spade* crosses the canopy to recover the three **Semi Antichi** and
rekindle the heart of **la Grande Ceiba**.

### 5.3 Characters and weapons

The player picks one hero per save. Both weapons are owned from the start and swapped at any time.

| Hero | Role | Weapon 1 | Weapon 2 |
|---|---|---|---|
| **Ambra**, la Cacciatrice | Agile ranger | *Arco di Ossidiana* — ranged, charged shots | *Lame Gemelle* — fast melee combos |
| **Toro**, il Guardiano | Heavy defender | *Martello Sismico* — slow, wide, staggering | *Ascia Bipenne* — medium speed, cleaving |
| **Iara**, la Sciamana delle Acque | Caster and healer | *Bastone delle Maree* — ranged water bolts | *Falce di Luna* — sweeping mid-range melee |
| **Zeno**, l'Inventore | Gadgeteer | *Guanto Voltaico* — melee, chains between enemies | *Balestra a Rampino* — ranged, pulls light enemies |

### 5.4 Superpowers (the list required by spec P4)

Both powers are always available: **Tab** casts the first, **Maiusc (Shift)** the second. Values are *(initial)* and
live in `assets/data/powers.ron`.

| Hero | Key | Superpotere | Effect | Energia | Ricarica |
|---|---|---|---|---|---|
| Ambra | Tab | **Pioggia di Spine** | Thorn volley over a 6 m circle: damage and slow | 30 | 12 s |
| Ambra | Maiusc | **Balzo del Giaguaro** | 12 m dash through enemies, untouchable while moving; next hit is critical | 20 | 8 s |
| Toro | Tab | **Scossa Tellurica** | Ground slam, 7 m shockwave: damage and 1.5 s stun | 35 | 14 s |
| Toro | Maiusc | **Corteccia di Ferro** | 8 s: 60 % less damage taken, nearby enemies are drawn to him | 30 | 20 s |
| Iara | Tab | **Marea Curativa** | Heals 35 % of life over 5 s and removes harmful effects | 40 | 18 s |
| Iara | Maiusc | **Spirito dell'Anaconda** | Water serpent surges 15 m in a line: damage and knock-back | 35 | 12 s |
| Zeno | Tab | **Impulso EMP** | 8 m pulse: robots are stunned 3 s and take double damage; others are shocked | 35 | 15 s |
| Zeno | Maiusc | **Sciame di Lucciole** | Firefly-drone swarm for 10 s: distracts enemies and wears them down | 30 | 20 s |

The same list is shown in game under *Menu → Superpoteri* and in the player guide `GUIDA.md`.

### 5.5 Enemies and random encounters

| Family | Enemies (P0 = required, P1 = planned) | Boss (P1) | Home zone |
|---|---|---|---|
| **Mostri** | *Ragno Tessitore* (webs slow, P0), *Giaguaro d'Ombra* (stalker, P0), *Pianta Carnivora* (ambusher, P1) | *Mapinguari* (forest folklore) | La Tana Profonda |
| **Robot** | *Drone Segatore* (flying, P0), *Sentinella Trivella* (melee walker, P0), *Torretta Laser* (ranged, P1) | *Colosso Disboscatore* | Il Cantiere d'Acciaio |
| **Troll** | *Troll di Fango* (throws mud, P0), *Troll delle Radici* (grabs and roots, P0), *Troll di Pietra* (armoured, P1) | *Re della Fangaia* | La Fangaia |

**Encounter director.** While the hero explores a wild area, a seeded roll decides when and what attacks. Inputs:
zone danger, hero level, time since the last fight (a pity timer guarantees quiet stretches and eventual action),
and difficulty. Enemies arrive from out of sight (from the undergrowth, from above, out of the mud) with an audio
sting and the banner *"Imboscata!"*. Tables live in `assets/data/encounters.ron`. The logic is a pure function of
state and seed, so it is tested statistically.

### 5.6 Difficulty

Default **Facile**. The player can switch at any time in *Opzioni → Gioco*; it applies to new spawns.

| Parameter *(initial)* | Facile | Medio | Difficile |
|---|---|---|---|
| Enemy life | ×0.75 | ×1.0 | ×1.4 |
| Enemy damage | ×0.6 | ×1.0 | ×1.5 |
| Mean time between encounter rolls | 90 s | 60 s | 40 s |
| Group size | 1–2 | 2–3 | 3–5 |
| Attack warning time | ×1.3 | ×1.0 | ×0.8 |
| Enemy attack cooldown | ×1.3 | ×1.0 | ×0.75 |
| Life regeneration out of combat | fast | slow | none |
| Fall damage | none | 50 % | 100 % |
| Vine catch radius | 2.0 m | 1.4 m | 1.0 m |

Balance bands, checked by headless arena simulation with a simple scripted player: win rate in standard encounters
≥ 95 % on Facile, 70–90 % on Medio, 40–70 % on Difficile.

### 5.7 Controls

Default scheme, designed so a trackpad alone is comfortable:

| Input | Action |
|---|---|
| Left click or tap on the ground | Run there; hold to keep running toward the pointer |
| Left click on an enemy | Lock target; with a close-combat weapon also run up to it. Hold to stay on its heels |
| Left click on a vine or a branch marker | Smart traversal: the hero runs, jumps and grabs |
| Two-finger scroll, wheel, pinch | Zoom |
| Right-button drag (or Alt + drag) | Orbit camera; otherwise the camera follows by itself |
| Pointer at the left or right screen edge | Slow camera turn (optional) |
| **Invio (Enter)** | Main action. Context-sensitive and always shown on screen: *Attacca*, *Afferra la liana*, *Lasciati andare*, *Parla*, *Raccogli* |
| **Tab** (or Q) | Superpotere 1 |
| **Maiusc (Shift)** (or E) | Superpotere 2 |
| Spazio or right click | Dodge roll |
| 1 / 2, or click the weapon icon | Switch weapon |
| H | Healing item |
| M / C | Map / character sheet |
| Esc or P | Pause |
| F | Full screen |

Enter resolves in this order: let go if swinging → grab a highlighted vine or ledge → interact → attack.
Every binding is remappable and stored with the settings (after the base game). WASD and the arrow keys move as well; a gamepad is P2.

Browser specifics the input layer must handle: prevent the default action of Tab (focus change) and of pinch
(page zoom); normalise wheel deltas; treat a short right click as dodge and a drag as orbit; pause on focus loss
and when full screen ends; start audio on the first key press at the title screen.

### 5.8 Traversal

The forest has three walkable layers: floor, understory (roots, logs, rocks) and canopy (giant branches, walkways,
platforms). Vines connect them.

| Move | Behaviour |
|---|---|
| **Swing** | Grabbing a vine turns the hero into a pendulum on the vine's anchor. Pointer direction steers and pumps the swing. Enter releases with the bob's velocity |
| **Chain** | While airborne, a vine inside the catch radius is highlighted; Enter catches it and keeps the momentum |
| **Smart traversal** | Clicking a vine or branch marker plans the run-up, jump and grab automatically |
| **Climb** | Vines along trunks work as ladders between layers |
| **Assisted jump** | Clicking a far branch shows a landing marker (green in range, red out of range) and performs an exact ballistic jump |
| **Fall** | Safety vines on Facile; fall damage by difficulty |

The kinematics are deterministic pure Rust (`ts_traversal`), stepped at 60 Hz and unit-tested: energy stays within
tolerance during a swing, release velocity is tangential, a planned jump lands within 10 cm of its target.
World generation validates that canopy routes exist: every required destination is reachable in the anchor graph.

### 5.9 World

One continuous map of about 1 km × 1 km *(initial)*, generated from `world_seed` and split into 64 m chunks.

| Zone | Character |
|---|---|
| **Villaggio Sospeso** | Tree-top hub: quest givers, checkpoint, training vines |
| **La Fangaia** | Flooded forest and mud; troll territory |
| **Il Cantiere d'Acciaio** | Clear-cut scar with machinery; robot territory |
| **La Tana Profonda** | Dark old-growth jungle; monster territory |
| **La Grande Ceiba** | The colossal central tree; finale |

### 5.10 Progression and quests

- Levels 1–20 from XP. Each level raises life, energy and damage; power ranks unlock at set levels.
- Main quest: recover the three *Semi Antichi* (one per hostile zone, each guarded), then return to la Grande Ceiba.
- Side content (P1): zone discovery, hidden canopy routes, optional bosses.
- Checkpoints (*Altari*) restore the hero and autosave.

### 5.11 Console feel

Flow: splash → **"Premi INVIO per iniziare"** over a live forest backdrop → main menu (*Continua, Nuova partita,
Opzioni, Superpoteri, Comandi, Riconoscimenti*) → character select with a rotating 3D preview → loading screen with
tips → game → pause menu → game over and continue.

HUD: *Vita* and *Energia* bars, two power icons with key glyph and cooldown sweep, weapon icon, contextual Enter
prompt, target frame, compass with quest marker, zone-discovery banners (*"Hai scoperto: La Fangaia"*), save indicator
(*"Salvataggio in corso…"*). Feedback: hit-stop, camera shake (adjustable), low-life vignette. Menus are fully
navigable by mouse and by keyboard. A **Prestazioni (60 fps) / Qualità (30 fps)** switch mirrors console modes.

### 5.12 Saving (one slot)

- Exactly one save slot per installation. *Nuova partita* asks *"Sovrascrivere il salvataggio esistente?"* when one exists.
- Manual save from the pause menu; autosave at checkpoints and when the page is hidden or closed. Since version 1.0.2 also every ten seconds in the
  running game and at the beginning of a pause, without a word, because Safari tells a page nothing when somebody quits it.
- Settings (graphics, audio, controls) are stored separately and survive a new game.
- Two devices saving to the same server: a revision counter detects the conflict and the game asks before overwriting.

### 5.13 Italian language rules

- No player-facing string is written in code. Code uses keys; text lives in `assets/i18n/it/<crate>.ftl`, one file
  per crate, so owners never edit the same file.
- Correct accents and apostrophes (*è, più, perché, qualità, l'Inventore*), informal *tu*, consistent glossary:
  Vita, Energia, Ricarica, Superpotere, Liana, Altare, Salvataggio, Facile / Medio / Difficile.
- Fonts must cover Italian accented letters and carry an open licence (OFL).
- A lint in `cargo xtask ci` fails on missing keys, unused keys and string literals passed to UI text.

## 6. Architecture

### 6.1 Workspace and ownership

Package names carry the `ts_` prefix. "Pure" means no engine dependency: plain Rust, `glam`, `serde`.

```
Cargo.toml  rust-toolchain.toml  .cargo/config.toml  CLAUDE.md  README.md  GUIDA.md
config/thespade.example.toml
crates/
  core/        ts_core        pure   ids, units, seeded RNG streams, shared data schemas (chunk, tree, anchor formats)
  collision/   ts_collision   pure   solid shapes, the controller that moves bodies, sweeps and probes
  rules/       ts_rules       pure   stats, damage, status effects, difficulty, XP
  arsenal/     ts_arsenal     pure   the 8 weapons and 8 powers as data plus pure simulation
  traversal/   ts_traversal   pure   vine pendulum, catch, climb, ballistic jump solver, grab selection
  nav/         ts_nav         pure   walkability grid, A*, path smoothing, steering
  ai/          ts_ai          pure   enemy state machines, perception, encounter director
  worldgen/    ts_worldgen    pure   terrain, zones, water, chunk layout
  flora/       ts_flora       pure   giant trees, understory, ground cover, rocks; LODs and billboards
  routes/      ts_routes      pure   vines, walkways, anchor graph, reachability validation
  save/        ts_save        pure   SaveGame model, versioning, migrations, storage trait, SQLite and JSON backends
  i18n/        ts_i18n        pure   Fluent loading, key registry, lint
  quality/     ts_quality     pure   GPU classification, tier presets, dynamic-resolution governor
  contracts/   ts_contracts   engine shared components, events, states, system sets (wraps ts_core types)
  app/         ts_app         engine app shell, states, loading, test hooks, URL parameters
  render/      ts_render      engine sun, sky, fog, shadows, post, render scale, tier switching, micro-benchmark
  materials/   ts_materials   engine forest shaders: terrain, bark, foliage with wind, vine, water
  world/       ts_world       engine chunk streaming, colliders, spawn markers
  input/       ts_input       engine pointer and key mapping, Enter resolver, remapping
  player/      ts_player      engine kinematic controller: ground, air, swing, climb
  animation/   ts_animation   engine animation state machine, blending, hand IK, vine rope
  camera/      ts_camera      engine spring arm with collision, follow, zoom, orbit
  combat/      ts_combat      engine attacks, hit detection, targeting, dodge, death and respawn
  powers/      ts_powers      engine the 8 powers: effects, energy, cooldowns
  enemies/     ts_enemies     engine enemy entities, AI adapters, encounter spawning
  ui/          ts_ui          engine menus, options, codex, focus navigation
  hud/         ts_hud         engine bars, power icons, Enter prompt, compass, banners
  story/       ts_story       engine quests, dialogue, checkpoints, tutorial
  audio/       ts_audio       engine ambience, music, effects, mixer
  net/         ts_net         engine save and settings client (HTTP in the browser, direct storage natively)
bins/
  thespade/          composition root: registers every plugin; native and WASM entry points
  thespade-server/   axum server (no engine dependency)
xtask/               setup, bake, fetch-assets, build-web, serve, play, ci, e2e, bench, balance, dist
web/                 index.html, boot.js (probe and bundle choice), styles, error pages (Italian)
e2e/                 Playwright tests
assets/              i18n/it/<crate>.ftl, data/<topic>.ron, fonts/, LICENSES.md; baked/ and vendor/ are git-ignored
                     (shaders live in the crate that owns them: crates/<name>/shaders/)
docs/                STATUS.md, ARCHITECTURE.md, adr/, SPEC_COMPLIANCE.md, FINAL_REPORT.md
spikes/              M0 experiments; deleted at the end of M1, once useful code has moved into real crates
```

Ownership (§8.3): **two agents never work in the same crate at the same time.** Items that touch the same crate
must be chained with `dependsOn`, which puts them in different waves. Data folders under `assets/` only need
disjoint files. `crates/core`, `crates/contracts`, the workspace manifests and `bins/thespade` are **shared**:
only the integrator and a milestone's single contracts item edit them.

### 6.2 Dependency rules (checked by `cargo xtask ci` using `cargo metadata`)

1. Pure crates never depend on an engine crate. They may depend on other pure crates, without cycles.
2. Engine feature crates depend on `ts_contracts` and pure crates, **never on each other**.
3. Only `bins/thespade` depends on all feature crates.
4. `thespade-server` depends on `ts_save` and `ts_core` only.
5. Third-party crates are declared once in `[workspace.dependencies]`. Prefer first-party engine features and
   engine-independent crates. Each third-party engine plugin needs an ADR, because plugins lag engine releases.

Rules 1–3 let agents build and test their own crate with `cargo check -p` and `cargo test -p` without waiting for
siblings. All game rules sit in fast pure crates; the engine crates are thin adapters.

### 6.3 Runtime model

```
 Browser tab                                     Host (any OS)
 ┌───────────────────────────────┐   HTTPS/HTTP  ┌───────────────────────────┐
 │ boot.js → probe → pick bundle │ ────────────▶ │ thespade-server           │
 │ WASM game (engine, 1 thread)  │ ◀──────────── │  static files (br/gzip)   │
 │  save client ── /api/* ───────┼──────────────▶│  /api/save  /api/settings │──▶ SQLite (1 slot)
 └───────────────────────────────┘               │  config/thespade.toml     │
 Native game ─ uses ts_save directly ───────────▶└───────────────────────────┘
```

- **States:** `Loading → Title → MainMenu → CharacterSelect → InGame`, and inside the game `Running ⇄ Paused`, `Fallen`, `Won`
  (`ts_contracts`). The forest is built once while loading and is the backdrop of title and menus.
- **Fixed 60 Hz simulation** with interpolated rendering. Input is sampled every frame and queued with timestamps,
  so a key press is never lost and acts on the next tick.
- **System order:** Input → Intent → Simulation (traversal, combat, AI) → PostSim (camera, animation parameters) → Presentation.
- **Determinism:** seeded RNG streams per system, no wall-clock time in simulation. Same seed and input script give
  the same state hash; a test enforces it.
- **Collision:** kinematic capsule controller over static world shapes (heightfield, capsules for trunks and branches).
  Default: engine-independent collision queries *(default: `parry3d`)* rather than a full physics engine.

### 6.4 Rendering and quality tiers

Forward rendering. The forest (terrain, bark, foliage, vines, water) uses purpose-built shaders with tier switches:
lean lighting with baked ambient occlusion at the bottom, full PBR at the top. Heroes and enemies are few, so they
use the engine's standard PBR material on every tier. Static world geometry is merged per chunk with three LODs and
billboards for far trees. This keeps draw calls low on WebGL2, which has no compute shaders, so the engine's
GPU-driven batching is not expected to work there (confirm in M0).

| Tier | Typical hardware | Backend | Internal resolution | Shadows | Anti-aliasing | Foliage / view distance | Extras |
|---|---|---|---|---|---|---|---|
| **T0 Basso** | Intel UHD-class iGPU (this laptop in a browser) | WebGL2 | 67–80 %, never under 720p | 1 cascade + projected canopy dapple | FXAA | 40 % / 120 m | Height and distance fog, baked AO, light-shaft cards |
| **T1 Medio** | Iris Xe, Radeon iGPU, older dGPU | WebGL2 or WebGPU | 75–100 % | 2 cascades | FXAA | 65 % / 180 m | + bloom, better water |
| **T2 Alto** | Discrete GPU, Apple Silicon | WebGPU | 100 % | 3 cascades | TAA | 100 % / 260 m | + ambient occlusion, volumetric fog, contact shadows |
| **T3 Ultra** | Strong dGPU, native build | WebGPU / native | 100 % | 4 cascades | TAA | 130 % / 350 m | Everything on |

Tier contents are *(initial)*. Which effects actually exist on WebGL2 in the pinned engine is **verified in M0**, not assumed.

Adaptation pipeline (spec P6):

1. **`boot.js` probe:** secure context? WebGPU adapter? WebGL2 and its renderer string? cores, memory, DPR.
   Software renderers get an Italian message explaining how to enable hardware acceleration.
2. **Bundle choice:** WebGPU bundle when a real adapter exists, else WebGL2. `?backend=gl|gpu` overrides.
   If the WebGPU bundle fails to start, the page reloads on WebGL2.
3. **Micro-benchmark** during the loading screen picks the tier; the result is stored with the settings.
4. **Dynamic resolution:** a governor in `ts_quality` holds the frame-time target by moving the 3D render scale
   between a floor and 100 %, with hysteresis. UI always renders at native resolution. Under sustained overload it
   also lowers foliage density and view distance.
5. **Manual control:** *Opzioni → Grafica* (tier, individual switches, 30/60 fps mode) and `graphics.preset` in the config file.

Other requirements: handle the 1.1 device pixel ratio exactly (size the canvas in physical pixels); pre-compile
shaders during loading to avoid first-use stutter; survive WebGL context loss by reloading the scene.

### 6.5 Asset pipeline

| Step | Rule |
|---|---|
| **A. Procedural (preferred)** | `cargo xtask bake` generates terrain, trees, vines, rocks, ground cover, colliders, nav grid and texture sets from `world_seed`, deterministically (pure-Rust maths, no platform maths library). Output goes to `assets/baked/` (git-ignored) with a hashed manifest. Target: under 10 minutes on this laptop, cached |
| **B. Pinned CC0** | `cargo xtask fetch-assets` downloads by URL and SHA-256 into `assets/vendor/` (git-ignored) and records source and licence in `assets/LICENSES.md`. Candidates to verify at download time: Poly Haven and ambientCG (PBR textures, sky HDRIs), Quaternius (rigged characters, animation library), Kenney (interface, audio) |
| **C. User supplied** | `assets/user/` overrides anything, so the owner can drop in purchased or self-made assets |

Characters are the weakest point of a no-artist pipeline. Plan: CC0 rigged base bodies and animation clips (step B),
made distinct per hero with outfits, attachments and colour. Vine-swing and climb poses, absent from stock libraries,
are layered procedurally (pose blending and hand IK). M0 spike S7 proves or disproves this. Fallback: stylised
procedural humanoids, recorded as a known realism limitation.

Audio: layered forest ambience per zone, state-driven music (menu, explore, combat, boss), effects. Sources follow
the same A/B/C rule. Backend *(default)*: the engine's audio natively; in the browser, WebAudio directly if spike S4
shows crackling under load.

### 6.6 Web delivery and server

- Two bundles built by `cargo xtask build-web`: `dist/web/gl/` (default features) and `dist/web/gpu/` (`--features webgpu`).
  Optimised with `wasm-opt`, pre-compressed with Brotli and gzip, content-hashed file names, long cache lifetime;
  `index.html` is never cached.
- `thespade-server` serves `application/wasm` correctly, negotiates compression, sends COOP/COEP headers, limits
  request sizes, never lists directories and resolves paths strictly inside the web root.
- **HTTP on 8080 and HTTPS on 8443** *(initial)*. On first run the server creates a self-signed certificate for the
  host name and LAN addresses. At start it prints the URLs: `http://localhost:8080` for this PC and
  `https://<lan-ip>:8443` for other devices. The plain-HTTP page on the LAN still plays on WebGL2 and tells the
  player, in Italian, how to open the HTTPS address for the best graphics.
- `cargo xtask play-web` starts the server and opens the browser in app mode, full screen. An installable PWA is P2.
- The server has no accounts by design (one household, one slot). Anyone on the network can overwrite the save;
  the README says so, and `server.bind = "127.0.0.1"` restricts it to this PC.

### 6.7 Save API, storage and configuration

| Endpoint | Behaviour |
|---|---|
| `GET /api/save` | `200` with the save and its revision, or `204` when the slot is empty |
| `PUT /api/save` | Validates size (≤ 256 KB), schema version and checksum; needs the current revision (`If-Match`) or returns `409`; atomic replace; keeps one internal backup copy |
| `DELETE /api/save` | Empties the slot |
| `GET` / `PUT /api/settings` | Graphics, audio, controls |
| `GET /api/config` | Public game defaults (language, default difficulty, world seed) |
| `GET /api/health` | Liveness and versions |

Storage: SQLite through `rusqlite` with the bundled library, so no system database is needed on any OS.
Table `save_slot(id INTEGER PRIMARY KEY CHECK (id = 1), revision, schema_version, updated_at, payload, checksum)`
makes a second slot impossible. `SaveGame` is versioned with tested migrations. A JSON-file backend implements the
same trait. The native game uses `ts_save` directly, with the file in the platform data directory.

```toml
# config/thespade.toml (created from thespade.example.toml on first run; THESPADE_* env vars override)
[server]
bind = "0.0.0.0"         # "127.0.0.1" = this PC only
http_port = 8080
https_port = 8443
tls = "auto"             # auto | off | files (cert_path, key_path)

[storage]
backend = "sqlite"       # sqlite | json
path = "data/thespade.db"

[game]
language = "it"
default_difficulty = "facile"    # facile | medio | difficile
world_seed = 20261223

[graphics]
preset = "auto"          # auto | basso | medio | alto | ultra
target_fps = 60
dynamic_resolution = true
min_render_scale = 0.67  # 720p on a 1080p screen
```

### 6.8 Test hooks

Built with the `testhooks` feature (on for dev and E2E builds, off in `dist`):

- `window.__thespade = { ready, state(), command(json), benchResult }`. `state()` returns JSON: app state, hero
  position and stats, traversal state, current Enter prompt key, target, entity counts, tier, render scale,
  frame-time statistics.
- URL parameters: `?scene=flat|vine_course|arena_<family>|forest_flythrough`, `seed`, `char`, `preset`, `bench`, `nosave=1`.
- The native binary accepts the same as flags and writes the same JSON: `--scene … --bench … --exit-after`.

E2E tests assert on `state()`, never on pixels. Screenshots are for the visual judge.

### 6.9 Budgets *(initial; M0 calibrates and records them in ADR-001)*

| Budget | Target |
|---|---|
| This laptop, Chrome, WebGL2, AC power, tier auto, `forest_flythrough` | Average ≥ 55 fps; 95th-percentile frame ≤ 22 ms; 99th ≤ 33 ms; no frame over 100 ms after loading; internal resolution ≥ 1280×720 |
| This laptop, native | Average ≥ 60 fps at an internal resolution of 900p or more |
| Responsiveness | Action starts on the next 60 Hz tick after the key press; camera reacts in the same frame |
| Main-thread CPU in the browser | Simulation ≤ 3 ms and whole frame ≤ 10 ms on this CPU (S2: the engine itself takes 5–6 ms) |
| Scene complexity at T0 | ≤ 250 draw calls with the shadow pass (S2: 6–9 µs each on the main thread), ≤ 600 k visible triangles |
| Loading on the LAN | First playable frame ≤ 20 s cold, ≤ 8 s with a warm cache |
| Download | Each WASM bundle ≤ 15 MB compressed; T0 world data ≤ 60 MB |
| Memory | Browser tab ≤ 1.2 GB at T0 |

## 7. Verification

### 7.1 Gates

| Gate | Command | Checks |
|---|---|---|
| G1 Style | `cargo xtask ci` | `rustfmt`, `clippy` with warnings denied, dependency rules (§6.2), i18n lint, name denylist |
| G2 Unit | `cargo xtask ci` | Unit and property tests of the pure crates |
| G3 Simulation | `cargo xtask ci` | Headless engine tests driven by input scripts; determinism hash |
| G4 Server | `cargo xtask ci` | API contract, single-slot constraint, atomic writes, backup recovery, headers, TLS generation |
| G5 Builds | `cargo xtask ci` | Native dev and release; WASM `gl` and `gpu` bundles; size budgets |
| G6 Browser E2E | `cargo xtask e2e` | Playwright in headed Chrome on the real GPU; scenarios of the milestone; asserts on `state()` |
| G7 Performance | `cargo xtask bench` | Budgets of §6.9, browser and native. **Exclusive run on AC power**; the report records the power state |
| G8 Visual | judge | Screenshots scored with the rubric in §7.2 |
| G9 Language and rights | judges | Italian quality; originality rule; licences in `assets/LICENSES.md` |
| G11 Platforms | `cargo xtask platforms` | Game and server type-check for Windows and macOS; the packages for Linux and Windows build and need no foreign library (§0.3) |
| G10 Spec audit | judge (M7) | Every row of §3 backed by a test, a measurement or a screenshot in `docs/SPEC_COMPLIANCE.md` |

A gate counts only with real command output. "Should work" is not evidence.

### 7.2 Visual rubric (0–5 per criterion, with screenshot file names as evidence)

1. Light and atmosphere: sun through canopy, soft shadow or dapple, depth haze, exposure.
2. Materials: surface response, texture detail, no visible tiling.
3. Vegetation: three layers present, density, variety, no obvious repetition.
4. Vines and traversal readability: vines look natural; grab targets are readable at a glance.
5. Characters and animation: proportions, skinning, foot sliding, transitions.
6. Effects and feedback: hits, powers, particles.
7. Interface: typography, layout, Italian text fits, console polish.
8. Image stability: aliasing, shimmer, LOD popping, resolution-scaling artefacts.

Pass: T0 average ≥ 3.0 with nothing under 2; T2 average ≥ 4.0 with nothing under 3. T2 is judged from the native
build on this laptop at reduced resolution, because this laptop's browser has no WebGPU.

### 7.3 Definition of done (every work item)

- Acceptance criteria met, with the commands and their real results in the report.
- Tests written first and passing; the item's crates pass `cargo check`, `clippy` and `cargo test`.
- Only owned paths changed; no new third-party dependency without the integrator.
- Player-facing text only through i18n keys; data-driven values in `assets/data/`, not constants.
- No per-frame heap allocation in hot systems; no `unwrap()` outside tests without a justifying comment; no `unsafe`.

## 8. Dynamic workflow

For the base game §0.5 adds a script of its own and time limits. All rules of this section stay valid.

### 8.1 Model and effort

- The orchestrator session runs on **Opus at max effort** (`claude --model opus --effort max`). The `opus` alias
  selects the newest Opus the installation offers; confirm with `/model`.
- Workflow agents **inherit the session model**. The script never sets `model`, so the swarm is exactly the model
  the session runs. Every `agent()` call sets `effort: 'max'` explicitly, as the spec's plan section requires.
- Preflight: if the session is not on Opus at max effort, stop and tell the user (§8.8).

### 8.2 Roles

| Role | Count per milestone | Writes | Job |
|---|---|---|---|
| **Orchestrator** | 1 (main session) | git, `docs/STATUS.md` | Runs the loop in §8.4, re-runs gates itself, commits, decides |
| **Planner** | 1 | nothing | Turns the milestone (§9) and the repo state into file-disjoint work items |
| **Owner** | 1 per item | own paths | Implements test-first |
| **Reviewer** | 1 per item per round | failing tests only | Independent, adversarial: re-runs commands, hunts defects, never fixes |
| **Integrator** | 1 | shared paths | Applies contract requests, wires the app, runs `cargo xtask ci`, fixes integration |
| **Evidence runner** | 1 per round | `artifacts/` | Alone on the machine: builds, E2E, benchmarks, screenshots |
| **Judges** | 1 per lens per round | nothing | Read evidence and code through one lens; default to fail when unproven |
| **Repairer** | 1 per area with blocking findings | that area | Fixes at the root and adds the missing test |

### 8.3 Swarm rules (M0 writes these into `CLAUDE.md`, which every agent receives automatically)

1. **Ownership.** Write only inside the paths you were given. Two agents never work in the same crate at the same
   time. Shared paths (§6.1) belong to the integrator. Need a contract change? Describe it in `contractRequests`
   and use a local stand-in.
2. **Git.** Agents never run git commands that change state (`commit`, `stash`, `checkout`, `reset`, `clean`).
   The orchestrator commits.
3. **Cargo.** One shared `target/`. Never `cargo clean`, `cargo update`, or delete `target/`. Build and test your
   own crates with `-p`. "Blocking waiting for file lock" is normal: wait. Use long timeouts or background runs.
   On this laptop never write `cd dir && command` (§4.1, shell quirk): run from the repository root with absolute
   paths or tool flags.
4. **Docs first.** The engine changed heavily in 0.19 and 0.20. Read the pinned sources in `~/.cargo/registry/src/`,
   the engine's examples and the migration guides before writing engine code. Do not write engine APIs from memory.
5. **Italian.** Player-facing text goes through `ts_i18n` keys in correct Italian (§5.13).
6. **Originality and licences.** §5.1. Every third-party file needs an entry in `assets/LICENSES.md` before use.
7. **Evidence.** Report only what you ran, with real results. Failing is acceptable; hiding it is not.
8. **Measurements.** Only the evidence runner benchmarks. Nobody starts the game or the server on the standard ports
   while it works.
9. **Root causes.** Fix the cause, not the symptom. Never weaken a test or a budget to pass a gate; budgets change
   only by ADR with measurements.
10. **Scope.** Stay inside the brief. Record ideas beyond it as `openIssues`.

### 8.4 The orchestrator's loop

```
preflight: Opus + max effort?  sudo -n true?  AC power?  disk?   → else §8.8
if docs/STATUS.md exists: resume from it; else start at M0
for M in M0, B (the base game, §0.5), M2 … M7:
  1. scout     read docs/STATUS.md, git log, the repo; confirm the previous milestone tag
  2. bootstrap (M0 only, inline before any agent) §4.4 installs, git init, workspace skeleton,
               CLAUDE.md, pinned versions, warm native and WASM builds, record cold build times
  3. run       Workflow with the script of §8.5 and args { milestone: M, lenses: <§9> };
               first time pass it inline, afterwards reuse the returned scriptPath
  4. read      the result; on 'needs-attention' read the blocking list and choose:
               resume the run after a small fix, or run a focused follow-up; never declare green by fiat
  5. verify    re-run the milestone's gates yourself (§7.1); open three screenshots yourself on visual milestones
  6. record    commit with the gate results, tag mN, update docs/STATUS.md
  7. continue  with the next milestone without asking, unless §8.8 applies
final: M7 exit criteria met → final report (§9, M7)
```

The orchestrator stays in the loop between workflows on purpose: each run is one well-scoped fan-out, and what it
found shapes the next one.

### 8.5 The workflow script

One script serves every milestone. It is dynamic in three ways: the planner derives the work items at run time from
this plan and the repository; dependency waves are computed from the planner's answer; the verify-and-repair loop
runs until no blocking finding remains or the round limit is reached.

```js
export const meta = {
  name: 'thespade-milestone',
  description: 'TheSpade Adventures: run one milestone (plan, implement, review, fix, integrate, evidence, judge, repair)',
  whenToUse: 'Once per milestone of plan/videogame_plan.md, with args { milestone: "M3" }',
  phases: [
    { title: 'Plan', detail: 'decompose the milestone into file-disjoint work items' },
    { title: 'Implement', detail: 'one owner per work item, tests first' },
    { title: 'Review', detail: 'independent adversarial review per item' },
    { title: 'Fix', detail: 'owner fixes confirmed findings, then re-review' },
    { title: 'Integrate', detail: 'wire crates together, run the full gate' },
    { title: 'Evidence', detail: 'exclusive run: builds, E2E, bench, screenshots' },
    { title: 'Judge', detail: 'parallel read-only judges over the evidence' },
    { title: 'Repair', detail: 'fix blocking findings, re-gate, loop' },
  ],
}

const cfg = Object.assign({ maxParallel: 4, maxFixRounds: 2, maxVerifyRounds: 3, lenses: null }, args || {})
const M = cfg.milestone
if (!M) throw new Error('args.milestone is required, e.g. { milestone: "M1" }')

const MAX = { effort: 'max' } // the model is inherited from the session, which must be Opus
const PLAN = 'plan/videogame_plan.md'
const RULES = 'Obey CLAUDE.md. Write only inside the paths you own. Never run git commands that change state, ' +
  'cargo clean, cargo update, or anything that deletes target/. The engine APIs changed a lot recently: read the ' +
  'pinned crate sources and docs before writing engine code. Report only what you actually ran, with real results.'

const ITEMS = { type: 'object', required: ['items'], properties: { items: { type: 'array', items: {
  type: 'object', required: ['id', 'title', 'owns', 'brief', 'acceptance'], properties: {
    id: { type: 'string' }, title: { type: 'string' },
    owns: { type: 'array', items: { type: 'string' } },
    brief: { type: 'string' },
    acceptance: { type: 'array', items: { type: 'string' } },
    dependsOn: { type: 'array', items: { type: 'string' } } } } } } }

const REPORT = { type: 'object', required: ['status', 'summary', 'commands'], properties: {
  status: { type: 'string', enum: ['done', 'partial', 'blocked'] },
  summary: { type: 'string' },
  filesChanged: { type: 'array', items: { type: 'string' } },
  commands: { type: 'array', items: { type: 'object', required: ['cmd', 'passed'], properties: {
    cmd: { type: 'string' }, passed: { type: 'boolean' }, note: { type: 'string' } } } },
  contractRequests: { type: 'array', items: { type: 'string' } },
  openIssues: { type: 'array', items: { type: 'string' } } } }

const FINDINGS = { type: 'object', required: ['verdict', 'findings'], properties: {
  verdict: { type: 'string', enum: ['pass', 'fail'] },
  findings: { type: 'array', items: { type: 'object',
    required: ['id', 'severity', 'owner', 'title', 'evidence', 'expected'], properties: {
      id: { type: 'string' },
      severity: { type: 'string', enum: ['blocker', 'major', 'minor', 'nit'] },
      owner: { type: 'string' }, title: { type: 'string' },
      evidence: { type: 'string' }, expected: { type: 'string' } } } },
  metrics: { type: 'array', items: { type: 'object', required: ['name', 'value'], properties: {
    name: { type: 'string' }, value: { type: 'number' }, unit: { type: 'string' } } } } } }

const LENS = {
  'functional-spec': 'Does the build do what the milestone exit criteria and videogame_specs.md require? Use the E2E logs and state dumps.',
  'performance': 'Compare the bench reports with the budgets in plan section 6.9. A missed budget on this laptop is at least major. Look for hitches, memory growth and bundle size.',
  'visual-realism': 'Open the screenshots and score them with the rubric in plan section 7.2. Cite file names for every score.',
  'italian-language': 'Every player-facing string must be correct, natural Italian with proper accents and a consistent glossary (plan 5.13). Look for overflowing, hardcoded or English text.',
  'code-architecture': 'Review the changes since the last milestone tag: bugs, broken dependency or ownership rules (plan 6.1, 6.2), missing tests, per-frame allocations, unwrap or unsafe misuse.',
  'robustness-security': 'Attack server and client on paper and with focused tests: malformed or oversized saves, path traversal, concurrent writes, focus loss, resize, context loss, server down.',
  'originality-licensing': 'Check the originality rule (plan 5.1) and that every third-party asset and dependency has a recorded, compatible licence in assets/LICENSES.md.',
}

const isBlocking = f => f.severity === 'blocker' || f.severity === 'major'
const card = i => 'Work item ' + i.id + ': ' + i.title + '\nYou own ONLY these paths: ' + i.owns.join(', ') +
  '\nBrief: ' + i.brief + '\nAcceptance criteria:\n- ' + i.acceptance.join('\n- ')
const SHARED = ['crates/core', 'crates/contracts', 'bins/thespade']
const SHARED_TEXT = 'crates/core, crates/contracts, the workspace manifests and bins/thespade'
const area = p => { // map a finding's owner to the crate or folder one repairer may edit
  const s = String(p || '').trim().replace(/^ts_([a-z0-9_]+)/, 'crates/$1')
  const m = /^(?:crates|bins)\/[^\/\s]+|^(?:web|e2e|xtask|assets|config)\b/.exec(s)
  return m && SHARED.indexOf(m[0]) < 0 ? m[0] : 'shared'
}

// ---- Plan -----------------------------------------------------------------------------------------
phase('Plan')
const plan = await agent(
  'You are the planner for milestone ' + M + ' of TheSpade Adventures. Read ' + PLAN + ' in full (the milestone is in ' +
  'section 9), docs/STATUS.md if present, and the repository as it is now. Split ' + M + ' into work items that ' +
  'engineers can build at the same time. Rules: two items may touch the same crate only if one lists the other in ' +
  'dependsOn, so they never run together; the shared paths (' + SHARED_TEXT + ') belong to at most one item, and ' +
  'every item needing its output lists it in dependsOn; leave out work that docs/STATUS.md records as done and ' +
  'verified; give each item a self-contained brief and acceptance criteria that can be checked by running ' +
  'commands. Do not write code.',
  { label: 'plan:' + M, schema: ITEMS, ...MAX })
if (!plan || !plan.items.length) return { milestone: M, status: 'nothing-to-do' }

const known = new Set(plan.items.map(i => i.id))
const done = new Set()
const waves = []
let rest = plan.items.slice()
while (rest.length) {
  let ready = rest.filter(i => (i.dependsOn || []).filter(d => known.has(d)).every(d => done.has(d)))
  if (!ready.length) { log('Dependency cycle in ' + rest.map(i => i.id).join(', ') + ': running one at a time'); ready = [rest[0]] }
  const wave = ready.slice(0, cfg.maxParallel) // refill every wave from everything that is ready by then
  waves.push(wave)
  wave.forEach(i => done.add(i.id))
  rest = rest.filter(i => !done.has(i.id))
}

// ---- Implement → Review → Fix (each item flows through on its own) -------------------------------
const results = []
for (let w = 0; w < waves.length; w++) {
  const wave = waves[w]
  log(M + ' wave ' + (w + 1) + '/' + waves.length + ': ' + wave.map(i => i.id).join(', '))
  const out = await pipeline(wave,
    item => agent(
      'You are the owner of one work item in milestone ' + M + '. ' + RULES + '\n' + card(item) +
      '\nWork test-first: write the tests that encode the acceptance criteria, then the code. Build and test only ' +
      'your own crates (cargo check -p, cargo test -p). If you need a change in a shared path, do not edit it: ' +
      'describe it in contractRequests and keep a local stand-in.',
      { label: 'impl:' + item.id, phase: 'Implement', schema: REPORT, ...MAX }),
    async (impl, item) => {
      if (!impl) return null
      let report = impl
      let review = null
      for (let round = 0; round <= cfg.maxFixRounds; round++) {
        review = await agent(
          'You are an independent reviewer. You did not write this code; your job is to find what is wrong with it. ' +
          RULES + '\n' + card(item) + '\nOwner report: ' + JSON.stringify(report) +
          '\nRe-run the acceptance commands yourself. Read the code for bugs, unmet criteria, untested paths and ' +
          'rule violations. You may add failing tests inside the owned paths that prove a defect; do not fix anything. ' +
          'Severity: blocker = broken or criteria unmet, major = real defect, minor = should improve, nit = cosmetic.',
          { label: 'review:' + item.id + '#' + round, phase: 'Review', schema: FINDINGS, ...MAX })
        const open = review ? review.findings.filter(isBlocking) : []
        if (!review || !open.length || round === cfg.maxFixRounds) break
        const fixed = await agent(
          'You own this work item and a reviewer found defects. ' + RULES + '\n' + card(item) +
          '\nFix every finding below at its root, keep or add the tests that prove it, and re-run the acceptance ' +
          'commands.\n' + JSON.stringify(open),
          { label: 'fix:' + item.id + '#' + (round + 1), phase: 'Fix', schema: REPORT, ...MAX })
        if (fixed) report = fixed
      }
      if (!review) log('No review for ' + item.id + ': treated as unverified')
      return { id: item.id, title: item.title, report, review }
    })
  results.push(...out.filter(Boolean))
}
const lost = plan.items.filter(i => !results.some(r => r.id === i.id)).map(i => i.id)
if (lost.length) log('Items without a result (agent failed or was skipped): ' + lost.join(', '))

// ---- Integrate ------------------------------------------------------------------------------------
phase('Integrate')
const shaky = results.filter(r => !r.review || r.review.findings.some(isBlocking)).map(r => r.id)
if (shaky.length) log('Entering integration with open or unverified findings: ' + shaky.join(', '))
const integration = await agent(
  'You are the integrator for milestone ' + M + '. ' + RULES + ' Exception: you alone may edit ' + SHARED_TEXT +
  '. The items below were built side by side in ' +
  'this working tree. 1) Apply the contract requests that are justified and adapt their callers. 2) Wire the new ' +
  'plugins and features into the app. 3) Run the full gate (cargo xtask ci, or the documented equivalent while ' +
  'xtask does not exist yet) and fix what fails at its root. 4) Record the gate results for ' + M +
  ' in docs/STATUS.md.\nItems: ' + JSON.stringify(results.map(r => ({ id: r.id, title: r.title,
    status: r.report.status, contractRequests: r.report.contractRequests || [], openIssues: r.report.openIssues || [] }))) +
  '\nItems with no result: ' + JSON.stringify(lost),
  { label: 'integrate:' + M, schema: REPORT, ...MAX })

// ---- Evidence → Judge → Repair, until clean -------------------------------------------------------
const lenses = (cfg.lenses || Object.keys(LENS)).filter(l => LENS[l])
let round = 0
let found = []
let unverified = []
while (round < cfg.maxVerifyRounds) {
  round++
  const dir = 'artifacts/' + M + '/round-' + round
  phase('Evidence')
  const evidence = await agent(
    'You are the evidence runner for milestone ' + M + ', round ' + round + '. Nothing else is running, so your ' +
    'measurements are valid. ' + RULES + ' Follow plan section 7.1: build what the gates need, start the server on ' +
    'the test ports with a temporary data directory, run the browser E2E suite in headed Chrome on the real GPU, ' +
    'capture the screenshots this milestone calls for, run the benchmarks in the browser and natively, and record ' +
    'whether the laptop is on AC power. Stop everything you started. Save all output under ' + dir + '/ and write ' +
    dir + '/INDEX.md describing each file. Do not change product code.',
    { label: 'evidence:' + M + '#' + round, phase: 'Evidence', schema: REPORT, ...MAX })

  phase('Judge')
  const verdicts = await parallel(lenses.map(lens => () => agent(
    'You are the ' + lens + ' judge for milestone ' + M + '. ' + LENS[lens] + ' Evidence is in ' + dir +
    '/ (start with INDEX.md). Requirements are in videogame_specs.md and ' + PLAN + ' (exit criteria of ' + M +
    ' in section 9). Do not start the game, the server or benchmarks yourself: missing evidence is a finding. ' +
    'Default to fail when a requirement is not proven. Name the owning crate or path in each finding. ' +
    'Evidence runner report: ' + JSON.stringify(evidence),
    { label: 'judge:' + lens + '#' + round, phase: 'Judge', schema: FINDINGS, ...MAX })))
  unverified = lenses.filter((l, i) => !verdicts[i])
  if (unverified.length) log('No verdict from: ' + unverified.join(', ') + ' (unverified, not passed)')
  found = verdicts.filter(Boolean).flatMap(v => v.findings)
  const open = found.filter(isBlocking)
  log(M + ' round ' + round + ': ' + found.length + ' findings, ' + open.length + ' blocking')
  if (!open.length || round === cfg.maxVerifyRounds) break

  phase('Repair')
  const byArea = {}
  open.forEach(f => { const a = area(f.owner); (byArea[a] = byArea[a] || []).push(f) })
  const repair = a => agent(
    'You are repairing ' + (a === 'shared' ? 'the shared paths (' + SHARED_TEXT + ') as integrator' : a) +
    ' in milestone ' + M + '. ' + RULES + ' Fix each finding at its root, ' +
    'add a test that would have caught it, and re-run the relevant commands.\n' + JSON.stringify(byArea[a]),
    { label: 'repair:' + a + '#' + round, phase: 'Repair', schema: REPORT, ...MAX })
  if (byArea.shared) await repair('shared') // alone first: shared changes can break every other build
  const areas = Object.keys(byArea).filter(a => a !== 'shared')
  for (let k = 0; k < areas.length; k += cfg.maxParallel) {
    await parallel(areas.slice(k, k + cfg.maxParallel).map(a => () => repair(a)))
  }
  await agent(
    'You are the integrator for milestone ' + M + '. Repairs were just made for: ' +
    JSON.stringify(open.map(f => f.id + ' ' + f.title)) + '. ' + RULES + ' Exception: you alone may edit ' +
    SHARED_TEXT + '. Run the full gate again and fix integration breakages at their root.',
    { label: 'regate:' + M + '#' + round, phase: 'Repair', schema: REPORT, ...MAX })
}

const blocking = found.filter(isBlocking)
return {
  milestone: M,
  status: blocking.length || unverified.length || lost.length ? 'needs-attention' : 'green',
  verifyRounds: round,
  items: results.map(r => ({ id: r.id, status: r.report.status, reviewed: !!r.review })),
  itemsWithoutResult: lost,
  integration: integration ? integration.status : 'missing',
  blocking,
  minor: found.filter(f => f.severity === 'minor'),
  unverifiedLenses: unverified,
}
```

### 8.6 Concurrency on this laptop

| Setting | Value | Why |
|---|---|---|
| Workflow cap | 6 agents at once (tool limit) | Judges use all six; they only read |
| `maxParallel` | 4 implementers or repairers, 6 for the base game | 4 cores; cargo serialises builds in the shared `target/` anyway |
| Shared-path work | Alone, never beside other writers | A broken contract crate breaks every build |
| Evidence runner | Alone | Benchmarks need the whole machine |
| Worktree isolation | Not used | Each worktree would rebuild the engine and cost several GB; strict ownership already prevents collisions |

On a stronger build machine raise `maxParallel` to 6 through `args`.

### 8.7 State, resume and git

- `docs/STATUS.md` is the single source of truth: milestone table (status, tag, gate results, key metrics),
  decisions with ADR links, known issues, next action. A fresh session resumes from it.
- `artifacts/<M>/round-<n>/` holds evidence; it is git-ignored except each `INDEX.md`.
- An interrupted run resumes in the same session with `Workflow({ scriptPath, resumeFromRunId })`; finished agents
  return from cache.
- Git: `git init` in M0; the orchestrator commits at milestone boundaries and after green integrations, with the gate
  results in the message, and tags `m0` … `m7`. No remote and no push unless the user asks.

### 8.8 Hard blockers: stop and ask the user

1. The session is not on Opus at max effort.
2. `sudo -n true` fails, or a required system package cannot be installed.
3. The engine fallback ladder (§10, R1) reaches its last step: abandoning the engine.
4. A spec requirement cannot be met without changing the spec.
5. A required asset has no verifiable licence and no procedural or CC0 substitute.
6. Anything that would push or publish, spend money, or change files outside the repository beyond §4.4.
7. The same gate still fails after three verify rounds and one focused follow-up run. Report options.

Everything else: decide, record the decision in `docs/STATUS.md`, continue.

### 8.9 Scale and cost

A milestone typically takes 40–60 agent runs (about 8 items × owner, reviewer and a fix round; the integrator;
two verify rounds with up to 7 judges and repairs). The whole plan is in the order of 300–450 max-effort agent runs.
That exceeds the default workflow-size guideline, so the launch query authorises the scale explicitly; the user can
also raise "Dynamic workflow size" in `/config`. Lens lists per milestone (§9) keep judges to those that matter.

## 9. Milestones

Priorities: **P0** required by the spec, **P1** planned, **P2** only if everything else is green.

### M0 — Fondamenta: bootstrap and risk spikes

Inline first (orchestrator): §4.4 installs; `git init`; workspace skeleton with empty crates; `CLAUDE.md` (§8.3);
`docs/STATUS.md`; pin the engine and every dependency against crates.io; warm native and WASM builds and record
cold build times.

| Spike (in `spikes/`) | Question it answers |
|---|---|
| S1 Dual web build | Do the `gl` and `gpu` bundles build and start? Does `boot.js` pick correctly in Chrome, Firefox and Brave here? |
| S2 Forest stress | With a representative load (about 600 k triangles, 400 draws, two foliage layers, one shadow cascade): frame times on this laptop in Chrome WebGL2 and natively, stock PBR versus a lean shader; does render scale with native-resolution UI work? |
| S3 Input capture | Enter, Tab, Shift, wheel, pinch, right-drag, full screen, focus loss: all captured correctly in the browser on a trackpad? |
| S4 Audio | Does engine audio stay clean in WASM under load, or is WebAudio needed? |
| S5 Server | Static serving with compression and correct WASM type, self-signed HTTPS, save round trip from WASM |
| S6 E2E harness | Playwright drives the canvas, reads `window.__thespade.state()`, takes screenshots, collects bench JSON |
| S7 Characters | A CC0 rigged body with animation clips, licence verified, animated in the WebGL2 build; skinning cost |
| S8 Decisions (after S1–S7) | Drafts ADR-001…007 in `docs/adr/` from the spike reports: engine pin and budgets, web bundles, render scale, audio, collision, character pipeline, UI approach |

Each spike owns its own crate under `spikes/`. S2's own timings are indicative only; the evidence round re-measures
with the machine to itself, and the orchestrator finalises the budgets in ADR-001 from those numbers.

Lenses: functional-spec, performance, code-architecture, originality-licensing.
**Exit:** ADR-001…007 accepted; go/no-go by §10 R1; skeleton passes the G1–G5 checks that exist so far; tag `m0`.

**Closed on 2026-12-23 by the owner's decision (§0):** finished are the build checks, the assets, S1, S2, S3 and the collision
experiment. S4 to S7 are dropped, S8 is one page. R1: *go*, with our own lean shaders.

### B — Il Gioco Base: the base game

Content §0.1, platforms §0.3, rules for what follows §0.4, stages and limits §0.5.

| Part | Owns | Deliverable |
|---|---|---|
| B.1 Ground | `crates/collision` | The controller of the collision experiment behind the interface of the game |
| B.2 Forest | `crates/worldgen`, `flora`, `routes`, `world` | Land, trees, platforms, vines, places, altars; built in cells around the camera |
| B.3 Hero | `crates/input`, `traversal`, `nav`, `player`, `camera` | Pointer and keys, running, leaping, swinging, climbing, dodging, camera |
| B.4 Looks | `crates/animation`, `assets/characters` | Four heroes with clothes, weapons and animation |
| B.5 Fights | `crates/rules`, `arsenal`, `combat`, `powers` | 8 weapons, 8 superpowers, damage, effects |
| B.6 Enemies | `crates/ai`, `enemies` | Spider, drone, troll, ambushes |
| B.7 Interface | `crates/i18n`, `ui`, `hud`, `story` | Screens, display, story, every Italian text, `GUIDA.md` |
| B.8 Light | `crates/materials`, `render`, `quality` | Materials, light, render scale, adaptation to the machine |
| B.9 Saving and server | `crates/save`, `net`, `bins/thespade-server`, `web`, `config` | One slot, settings, server, page |
| B.10 Platforms | `xtask`, `e2e`, `.github`, `README.md` | Start, package and check commands for all systems; play-through in three browsers |
| B.11 Sound | `crates/audio` | Ambience, effects, music, all synthesised |

The orchestrator owns `crates/core`, `contracts`, `unify`, `app`, `bins/thespade` and the root manifests.

Lenses of the closing workflow: functional-spec, player-experience, visual-realism, performance, platforms, italian-language.

**Exit:**

1. `cargo xtask ci` is green.
2. A script plays in Chrome, Brave and Firefox: title → new game → choice of hero → run → climb → at least four vines in a row → win
   a fight → take a seed → save → reload → *Continua* restores place, level and seeds. The desktop program plays the same on Linux.
   One run goes on to the ending.
3. Every weapon defeats an enemy and every superpower does what §5.4 says (tests).
4. The three families attack at random, by the tables of the chosen difficulty; Facile is preset.
5. Chrome on this laptop, full screen, AC power: at least 55 fps on average, 95 % of the frames within 22 ms, none over 100 ms after
   loading, 3D image of 1280×720 or more.
6. Every line of §0.3 is proven as far as it says. The packages for Linux and Windows lie in `dist/`; the check for macOS passes.
7. One slot: a restart of the server keeps the game, a second device cannot overwrite it unasked, `config/thespade.toml` is obeyed.
8. Every text is Italian and comes from `assets/i18n`; the superpowers are listed in the menu and in `GUIDA.md`.
9. Every third-party file has its licence in `assets/LICENSES.md`; the originality rule holds.
10. Pictures of this laptop score at least 3.0 on average in the rubric of §7.2, with nothing below 2.
11. `README.md` explains the start on Windows, macOS and Linux, `docs/ARCHITECTURE.md` where the next content goes in.

### What is left of M1 to M7 after the base game

| Milestone | The base game covers | Left to do |
|---|---|---|
| M1 | Everything but HTTPS. It is closed together with the base game | Self-signed HTTPS moves to M6 |
| M2 | Generator, forest shaders, light, render scale | 1 km × 1 km with five full zones, water, baking and loading in pieces; WebGPU bundle; tiers T2 and T3 |
| M3 | All moves, four heroes, camera, input | Way-finding over long distances, key remapping, finer animation |
| M4 | Rules, 8 weapons, 8 powers, three enemies, ambushes | Three required and three planned enemies, three bosses, power ranks, balance simulation |
| M5 | Screens, display, seeds, altars, ending, saving, sound | People of the village, dialogue, tutorial, map, character sheet, healing items, richer sound |
| M6 | Packages for Linux and Windows, three browsers | HTTPS, comfort options, macOS package, checks on real Windows and macOS machines, picture and speed of the larger world |
| M7 | – | Unchanged |

The sections below describe the whole of each milestone; only what the last column names is still built. The time limits of §0.5 and one
review per item apply to them as well; the lenses at the end of each milestone stay, with at most two rounds.

### M1 — Scheletro: contracts and a walking skeleton

| Item | Owns | Deliverable |
|---|---|---|
| 1.1 Contracts and composition root (first wave) | `crates/core`, `crates/contracts`, `bins/thespade` | States, components, events, system sets, data schemas; the binary that registers plugins |
| 1.2 Save model and storage | `crates/save` | `SaveGame`, migrations, SQLite and JSON backends |
| 1.3 Server | `bins/thespade-server`, `config/` | API (§6.7), static serving, TLS, config file |
| 1.4 Localisation | `crates/i18n` | Loader for `assets/i18n/it/*.ftl`, key lint; each owner adds its own strings file |
| 1.5 Quality logic | `crates/quality` | Classifier, tier presets, resolution governor |
| 1.6 App shell | `crates/app`, `web/` | States, loading, test hooks, URL parameters, `boot.js` |
| 1.7 First movement | `crates/input`, `crates/player`, `crates/camera` | Click-to-move on flat ground, follow camera |
| 1.8 First menus | `crates/ui` | Title, main menu, pause; keyboard and mouse focus |
| 1.9 Save client | `crates/net` | Browser HTTP and native direct storage; save and continue |
| 1.10 Tooling | `xtask/`, `e2e/` | `setup, build-web, serve, play, ci, e2e, bench`; first E2E test |

Lenses: functional-spec, code-architecture, robustness-security, italian-language.
**Exit:** E2E in Chrome on this laptop: title → *Nuova partita* → move by clicking → pause → save → reload → *Continua*
restores the position. Same natively. Served and played over `https://<lan-ip>:8443`. G1–G6 green.

### M2 — La Foresta: world and rendering

| Item | Owns | Deliverable |
|---|---|---|
| 2.0 World contracts (first wave) | `crates/core`, `crates/contracts` | Chunk, tree, anchor and manifest formats the generators and the loader agree on |
| 2.1 Terrain and zones | `crates/worldgen` | Heightfield, five zones, water |
| 2.2 Flora | `crates/flora` | Giant trees, understory, ground cover, rocks; LODs and billboards |
| 2.3 Vines and routes | `crates/routes` | Vines, walkways, anchor graph with reachability validation |
| 2.4 Bake and assets | `xtask/`, `assets/` | `bake` and `fetch-assets`: textures, colliders, nav grid, manifest, licences |
| 2.5 Streaming | `crates/world` | Chunk loading in time slices, colliders, markers |
| 2.6 Forest shaders | `crates/materials` | Terrain, bark, foliage with wind, vine, water; tier switches |
| 2.7 Light and image | `crates/render` | Sun, sky, fog, shadows, post, render scale, tier switching, micro-benchmark |

Lenses: performance, visual-realism, code-architecture, originality-licensing.
**Exit:** `forest_flythrough` meets §6.9 on this laptop in Chrome and natively; rubric criteria 1–4 and 8 pass for T0;
no frame over 100 ms while streaming; bake under 10 minutes.

### M3 — Il Movimento: hero, traversal, camera, input

| Item | Owns | Deliverable |
|---|---|---|
| 3.1 Traversal maths | `crates/traversal` | Pendulum, catch, climb, jump solver, grab selection; property tests |
| 3.2 Navigation | `crates/nav` | Grid A*, smoothing, steering |
| 3.3 Controller | `crates/player` | Ground, air, swing and climb states on real terrain and branches |
| 3.4 Animation | `crates/animation` | State machine, blending, hand IK on vines, rope rendering |
| 3.5 Camera | `crates/camera` | Spring arm with collision, auto-follow, zoom, orbit, swing framing |
| 3.6 Input | `crates/input` | Mapping of §5.7, Enter resolver and prompt, remapping, trackpad handling |
| 3.7 Four heroes | `assets/characters` | Distinct look per hero, attachments |

Lenses: functional-spec, performance, visual-realism, code-architecture.
**Exit:** E2E `vine_course`: eight consecutive vine transfers by scripted input; click-to-move reaches a target
behind obstacles; a key press acts on the next tick; the camera never enters geometry along the test path.

### M4 — Il Combattimento: heroes, powers, enemies, difficulty

| Item | Owns | Deliverable |
|---|---|---|
| 4.1 Rules | `crates/rules`, `assets/data` (rules) | Stats, damage, effects, difficulty tables, XP |
| 4.2 Arsenal | `crates/arsenal`, `assets/data` (arsenal) | 8 weapons and 8 powers as data plus pure simulation |
| 4.3 Fighting | `crates/combat` | Melee, ranged, combos, targeting, dodge, death and respawn |
| 4.4 Powers | `crates/powers` | The 8 powers with effects, energy and cooldowns |
| 4.5 Enemy minds | `crates/ai`, `assets/data` (encounters) | Family behaviours, perception, encounter director |
| 4.6 Enemy bodies | `crates/enemies`, `assets/enemies` | 6 enemy types (P0), then 3 more and bosses (P1) |
| 4.7 Balance (after 4.1, 4.2, 4.5) | `xtask/` (balance) | Headless arena simulation; tune the data tables to the bands of §5.6 |

Lenses: functional-spec, performance, code-architecture, italian-language.
**Exit:** each hero × weapon wins an arena E2E; each power has its effect verified through `state()`; encounter
statistics match the tables per difficulty; balance bands hold; Facile is the default.

### M5 — L'Avventura: flow, interface, audio, quests, saving

| Item | Owns | Deliverable |
|---|---|---|
| 5.1 Menus | `crates/ui` | Full flow of §5.11, character select, options, *Superpoteri* codex, credits |
| 5.2 HUD | `crates/hud` | Bars, power icons, Enter prompt, target, compass, banners |
| 5.3 Story | `crates/story`, `assets/data` (quests) | Three seeds, finale, dialogue, checkpoints |
| 5.4 Saving | `crates/net`, `crates/save` | Whole game state, autosave, one-slot flow, conflict prompt |
| 5.5 Sound | `crates/audio`, `assets/audio` | Ambience, music states, effects, mixer |
| 5.6 Italian pass (after 5.1–5.3) | `assets/i18n`, `GUIDA.md` | All strings, glossary, text fit, player guide |
| 5.7 Onboarding (after 5.3) | `crates/story` | Teaches pointer movement, Invio, Tab, Maiusc, vines |

Lenses: functional-spec, italian-language, visual-realism, robustness-security, code-architecture.
**Exit:** E2E: new game → tutorial → first ambush → first seed → save → close → *Continua*. No missing key, no
non-Italian text, one slot enforced end to end.

### M6 — La Rifinitura: polish, performance, packaging

| Item | Owns | Deliverable |
|---|---|---|
| 6.1 Speed | `crates/render`, `crates/world` | Profile-driven optimisation for T0; hitch removal |
| 6.2 Picture | `crates/materials`, `crates/flora`, `assets/` | Rubric-driven polish of materials, vegetation, effects |
| 6.3 Feel | `crates/player`, `crates/camera`, `crates/animation`, `crates/combat` | Camera, transitions, hit feedback, traversal assists |
| 6.4 Resilience | `crates/app`, `web/` | Context loss, hidden tab, resize, server down; Italian error screens |
| 6.5 Shipping | `xtask/`, `README.md`, CI config | `dist` packages; README; CI matrix (Linux, macOS, Windows); container clean build; Windows `cargo check` |
| 6.6 Comfort | `crates/ui`, `crates/input` | Reduce motion, shake slider, colour-safe HUD, remap screen |
| 6.7 Browsers | `e2e/` | Chrome, Firefox and Brave on this laptop |

Lenses: all seven.
**Exit:** every budget of §6.9 met; rubric passes for T0 and T2; `dist` runs from an empty directory; a clean
container clone builds and passes `cargo xtask ci`.

### M7 — Il Collaudo: final audit and release candidate

Run the workflow with `maxVerifyRounds: 4` and all lenses. The planner creates audit items instead of features:
a scripted full playthrough, chaos input (key mashing, resize, focus loss), save corruption and migration, server
attack surface, performance regression against M6, Italian QA, spec audit (G10), rights audit.

**Exit:** no blocking finding; `docs/SPEC_COMPLIANCE.md` backs every row of §3; tag `v1.0.0-rc1`;
`docs/FINAL_REPORT.md` and a final message to the user with: how to run it (server, native, other OSes), what was
measured on this laptop, what was verified only by CI or not at all (macOS, Windows, WebGPU on this laptop),
known limitations, and suggested next steps.

## 10. Risks and pre-decided fallbacks

| # | Risk | Mitigation and fallback (decided now, so the run does not stall) |
|---|---|---|
| R1 | The pinned engine misbehaves on WebGL2, or T0 misses its budget | Ladder: (1) lean forest shaders instead of stock PBR — the expected path; (2) lower the floor: 540p at 60 fps, or 720p at 30 fps in *Qualità* mode, recorded as a limit of this GPU, with the native build recommended here; (3) pin the previous engine minor; (4) replace the renderer — **hard blocker, ask** |
| R2 | Stale engine knowledge produces uncompilable code | Docs-first rule, pinned sources, compile gates, small crates |
| R3 | Slow builds throttle the swarm | Shared `target/`, pure crates, `maxParallel` 4, thin LTO, warm caches in M0 |
| R4 | Characters and animation look artificial | Spike S7 early; CC0 bodies and clips; procedural poses; fallback to stylised humanoids, stated openly |
| R5 | "Extremely realistic" exceeds what a browser on an iGPU can show | Realism bounded in §5.1; tiers scale up; rubric makes the bar explicit |
| R6 | Vine swinging feels wrong | Pure tunable maths, assists by difficulty, a dedicated course, a feel pass in M6 |
| R7 | Single-threaded WASM hitches | Offline bake, time-sliced streaming, shader pre-compilation, no-frame-over-100-ms gate |
| R8 | Self-signed HTTPS confuses LAN players | Plain HTTP still plays on WebGL2; Italian help page; documented in the guide |
| R9 | Tab and Shift collide with browser or OS behaviour | Default actions prevented; remappable; Windows sticky-keys prompt documented |
| R10 | Third-party plugins lag the engine | Avoided by default; each needs an ADR |
| R11 | macOS and Windows cannot be tested on this laptop | CI matrix, Windows `cargo check`, container clean build; the final report states what was not run |
| R12 | Agents overwrite each other | Ownership, single integrator for shared paths, no state-changing git by agents |
| R13 | Benchmarks distorted by battery or background load | Exclusive evidence step; AC recorded; results off AC are invalid |
| R14 | Eleven parts built at the same time do not fit together | Contracts, practice course and windowless stage in `ts_contracts` before the start; the orchestrator joins parts as soon as they arrive |
| R15 | Windows, macOS and Safari cannot be tried here | Same browser engines tested on Linux, cross-build and type check after every integration, CI file ready; every statement says *played*, *built* or *checked* (§0.3) |
| R16 | The base game is late | Time limits and the order of cuts in §0.5; a playable version from stage B2 on |
| R17 | A shortcut in the base game blocks the full game | §0.4, checked by the reviewers |

## 11. Assumptions (override any of these before launch)

1. "TheSpade Adventures" is the title; the heroes' order *la Compagnia delle Spade* is a proposed tie-in.
2. "Magic or super power with tabs or shifts" means Tab casts power 1 and Shift casts power 2.
3. "Average" difficulty is named *Medio*.
4. "One saving session" means one save slot per server or installation, shared by whoever plays there.
5. Italian is the only language at launch; the string system allows more later.
6. No accounts or passwords: this is a home-network game.
7. Single-player only.
8. Desktop browsers with keyboard and pointer are the target; phones and tablets are out of scope.
9. The repository stays local and private until the user chooses a licence and a remote.
10. Hero, enemy and place names, and all numeric values, are starting points for tuning.

## 12. Launch

The query below started the work on 23 December 2026. The owner's later decision (§0) comes before it where the two differ.

1. Keep the laptop on AC power. Close other heavy applications during benchmark steps.
2. In `/config`, raise or remove "Dynamic workflow size" (the query also authorises the scale).
3. Start the executor in this directory and confirm the model with `/model`:

   ```
   cd <the folder of this project>
   claude --model opus --effort max --permission-mode auto
   ```

   The swarm stalls if every command waits for approval, so pick a mode that lets it run: `auto`, or
   `acceptEdits` plus an allowlist for cargo, npm, git and xtask. Avoid `bypassPermissions` here: this machine
   has passwordless sudo.

4. Paste the query below.

```
ultracode

Read videogame_specs.md and plan/videogame_plan.md in this directory in full, then execute the plan end to end,
milestone by milestone, M0 through M7.

How to work
- You are the orchestrator and must be running as Opus at max effort. Check this first; if this session is not
  on Opus at max effort, stop and tell me.
- Use a workflow for every milestone: run the workflow script from plan section 8.5 with the Workflow tool
  (args { milestone: "M0" }, then M1 ... M7, with the lenses listed for each milestone in section 9) and
  orchestrate the work with subagents. Subagents inherit this session's Opus model: never override the model.
  Every agent() call sets effort: 'max'.
- Scale: I explicitly authorize large workflows, about 60 agent runs per milestone with 6 running at once.
  This is well beyond the default workflow-size guideline, and that is intended.
- Between workflows stay in the loop as plan section 8.4 describes: read each result, re-run the gates of
  section 7.1 yourself, commit only when they are green, update docs/STATUS.md, then start the next milestone
  without asking me.

Ground rules
- videogame_specs.md holds the requirements and you never change them. M0 may amend the plan's numbers and
  tool choices through ADRs, with measurements.
- For engine APIs, trust the pinned crate sources and current docs over memory (plan section 8.3).
- Passwordless sudo is available on this laptop. Install the toolchain and system packages of plan section 4.4
  yourself (rustup, sudo -n dnf install). Install nothing else system-wide.
- All player-facing text is Italian. All content is original (plan section 5.1).
- Never push or publish anything. Network use is limited to crates.io, rustup, npm and the pinned CC0 asset
  sources.
- Stop and ask me only for the hard blockers in plan section 8.8. Otherwise keep going until the exit criteria
  of M7 are met, then give me the final report described there.

If docs/STATUS.md already exists, resume from it instead of starting over.
```

## References (checked 2026-12-23)

- Bevy 0.20 release notes: https://bevy.org/news/bevy-0-20/
- Bevy 0.19 release notes: https://bevy.org/news/bevy-0-19/
- Migration guides: https://bevy.org/learn/migration-guides/0-19-to-0-20/ and https://bevy.org/learn/migration-guides/0-18-to-0-19/
- Bevy 0.20.0 features and MSRV: https://raw.githubusercontent.com/bevyengine/bevy/v0.20.0/Cargo.toml
- WebGPU on Linux in Chrome (rollout from Intel Gen12): https://developer.chrome.com/blog/new-in-webgpu-144
- Later Chrome WebGPU notes: https://developer.chrome.com/blog/new-in-webgpu-147-148 and https://developer.chrome.com/blog/new-in-webgpu-157-160
