# Architecture

How the game is built, where everything is, and where the next thing goes. Decisions with their measurements are in `docs/adr/`, the design of the
full game in `docs/design/`.

## 1. Three layers

```text
bins/thespade          names the fifteen parts (src/parts.rs) and starts the frame
      │
crates, engine         one part each, a Bevy plugin; they know ts_contracts and pure crates, never each other
      │
crates, pure           rules, plans, data; no engine, tests in seconds, same result in every program bit for bit
      │
assets/data/*.ron      every number that somebody may want to tune; assets/i18n/<language>/*.ftl every text
```

`cargo xtask ci` checks these directions (`xtask/src/deps.rs`). They are why ten parts could be built side by side, and why a part can be
replaced without touching the others.

**Pure:** `ts_core` who is who, progress, settings, random numbers · `ts_collision` solids and the controller of every body · `ts_rules`
difficulty, levels · `ts_arsenal` weapons and powers with their ranks as data · `ts_traversal` vines and leaps · `ts_nav` ways on foot, near by and across
the whole map · `ts_ai` what enemies see, decide and when they come · `ts_quests` quests and what the people of the village say · `ts_worldgen` the
plan of the forest · `ts_routes` platforms, vines, ladders · `ts_flora` everything that grows, as solids and as meshes · `ts_quality` steps of quality,
light · `ts_save` the saved game · `ts_i18n` texts.

**Engine:** `ts_contracts` what two parts have to agree on · `ts_app` window, page, failure, test hooks · `ts_input` · `ts_player` ·
`ts_camera` · `ts_animation` · `ts_combat` · `ts_powers` · `ts_enemies` · `ts_world` · `ts_materials` · `ts_render` · `ts_audio` ·
`ts_ui` · `ts_hud` · `ts_story` · `ts_net`.

**Programs:** `bins/thespade` the game, for the desktop and for the browser · `bins/thespade-android` the same parts as an app ·
`bins/thespade-ios` the same for iPhone and iPad, which only a Mac can make ·
`bins/thespade-server` pages, saved game and settings for browsers · `xtask` building, checking, packing.

## 2. One frame

```text
every frame          ts_input reads keys, wheel, pointer, fingers ──▶ FrameInput (camera, pause), Intent (hero)
60 times a second    Intent ▶ Movement ▶ Attack ▶ Damage ▶ Outcome                      SimSet, fixed steps
every frame          bodies between two steps ▶ camera ▶ effects ▶ interface           ShowSet
```

- Rules run in fixed steps, so a slow computer plays the same game with fewer pictures. Everything random comes from seeded streams.
- Keys and fingers are two ways to the same `Intent`: `Means` says which one the player uses now, a button on the display carries `Pad(Control)`.
- States: `Loading → Title → MainMenu → CharacterSelect → InGame`, and during the game `Phase`: `Running ⇄ Paused`, `Talking`, `Fallen`, `Won`.
  Whatever a part spawns for a state carries `DespawnOnExit`.
- Parts talk through the resources, components and messages of `ts_contracts`. Each says in its comment who writes it. Everybody else only
  reads it. This is the first file to read before working on any engine crate.
- Loading: a part that needs time reports its share to `Loading`. The title appears when all of them say 1.0.

## 3. The forest

`assets/data/world.ron` (zones, places, streams, floods, things put down by hand) and `flora.ron` (looks and habits) ▶ `ts_worldgen` land, water and places ▶ `ts_routes` platforms, vines, ladders ▶ `ts_flora` trees, plants, things ▶
**solids** (`Realm`) for the rules and **meshes** per cell for the eyes, both from the same plan, so what you see is what you touch.
Meshes are made around the camera while it moves, a little in every frame. Nothing in the code knows how large the forest is or how many
places it has.

`cargo test -p thespade --test routes` plays every vine in both directions, every ladder and every way from the start. **Run it after any
change of world.ron, hero.ron or the forest crates.**

## 4. Pictures at 60 per second

WebGL2 is the floor: one sun, one shadow map, no compute shaders. The budget is 250 draw calls for the
forest with its shadows, up to 60 more for everybody in it, and 3 ms of rules per step (ADR-001).

- One material per `Surface`, one mesh per cell and surface, colours and light of the leaves baked into the vertices.
- Surfaces come from photographs (CC0, `assets/LICENSES.md`). `tools/surfaces/bake.py` turns the files named in its `sources.json` into
  `assets/textures/*.jpg`: colours in the upper half, height or outline below. While the game loads, `ts_materials::photos` makes the smaller
  versions and a texture of slopes, about 60 ms for each. The 16 pictures of plants keep their density in every size. A missing file costs the
  look, never the game. Only the noise and the vines that can be grabbed are painted by the game itself (`paint.rs`).
- A leaf card says by the alpha of its colour which of the 16 pictures it shows (`ts_flora::Leaf`), so one draw call holds all plants of a cell.
- `ts_quality` holds the steps of quality, `ts_render::pace` watches the time per frame and moves between them; the interface always has the
  full resolution.
- Leaves between the camera and the hero open around him: `ts_render::sight` tells the shader where he is, with two numbers of the camera
  that this game does not use otherwise, so no material changes from frame to frame.
- Everything that will be seen is shown once behind the loading screen, so that no shader is prepared during the game.
- TAA, volumetric fog, contact shadows and ambient occlusion do not exist on WebGL2. They belong to the WebGPU bundle (M2, M6), which
  exists as a build (`--backend gpu`) and has no steps of its own yet.

## 5. Where the next thing goes

| Next … | Where |
|---|---|
| Hero | `ts_core::HeroId`; clothes in `spikes/s7-character/tools/lib/heroes/`, model by `fetch.mjs`; `looks.ron`, `gioco.ftl` |
| Weapon | `ts_core::WeaponId`, `weapons.ron`; new way to strike: `ts_arsenal::Form` and `ts_combat/attack.rs` |
| Power | `ts_core::PowerId`, `powers.ron`; next rank: one more entry in the list of every power there, and its key in `rank_texts`; new behaviour: `ts_arsenal::Spell` and `ts_powers/spells.rs`; picture: `Effect` in `ts_combat` |
| Enemy, also a boss | `ts_core::EnemyKind`, `enemies.ron`, `encounters.ron`, one file in `ts_enemies/kinds/`; new attack: `ts_ai::Form` |
| Place, zone, water, larger forest | `places`, `zones`, `streams`, `floods`, `pieces` in `world.ron`, looks and habits in `flora.ron`; new things: `ts_worldgen::Kind` and `ts_flora/props.rs`. Whoever changes the map raises `ts_core::MAP` (a test says so) |
| Way to move | a module in `ts_traversal`, a `Mode` in `ts_player` |
| Quest, person, what somebody says | `quests.ron`, `people.ron`, `dialoghi.ftl`; a new kind of task: `ts_quests::What` |
| Line of the story, seed, altar | `story.ron`, `story.ftl`, `ts_contracts::Places` |
| Key | `ts_core::Control` with its first key; the button for fingers: `Pad` in `ts_hud` |
| Screen, option | `ts_ui::flow::Page`, `options::Choice` |
| Thing on the display | a module in `ts_hud` |
| Sound, music | `audio.ron`; everything is synthesised in `ts_audio` |
| Text, language | `assets/i18n/<language>/*.ftl` |
| Thing to save | the type in `ts_core`, a step in `ts_save/schema.rs`, a sample; `ts_save::Slot` for something separate |
| Quality step, level, effect | a row or a column in `graphics.ron`, `pace::apply`; after the picture: `finish.wesl`. In the browser and in the app it ends straight in the window, so a pass after it has to hold back `Shorten` (`finish.rs`) and be looked at in the browser: on a computer the engine makes one more copy, and a mistake looks right there. `cargo run -p ts_render --example straight` compares both ways |
| Text for a store | `store/google`, `store/apple`; `python3 store/check.py` counts the letters |
| Platform | `ts_app/browser.rs` or `native.rs`, `ts_save::Medium`, `ts_net`, `xtask/src/platforms.rs` |

Most rows need no code outside their crate. If one does, the place is a message or a component in `ts_contracts`.

## 6. Tools for whoever works on it

| Tool | What for |
|---|---|
| `cargo xtask ci --quick`, `cargo xtask ci` | Gates G1 to G4, G1 to G5 |
| `cargo test -p thespade --test routes` | Is the forest still passable? |
| `cargo run -p thespade --example view -- [folder] [hero]` | The whole game without a window; pictures of every screen and place |
| `ts_contracts::Stage` | One part alone on the practice course, without a window, with pictures |
| Feature `testhooks` | The state of the game as JSON and commands from outside (`crates/app/src/hooks.rs`), in the browser and, with `--remote`, on the desktop |
| `cargo xtask e2e` | Plays the game like a person: browser or desktop program, on a screen nobody sees; `--visible` shows it |
| `cargo xtask dist --archive` | The package for this system in one file, which is then unpacked and started as a trial |
| `cargo xtask android`, `--bundle` | The app for Android as an `.apk`, and as a bundle for Google Play. `--emulator` and `--test` make one that obeys a script |
| `node e2e/play.mjs --gallery`, `--films` | Every weapon and power, and how the hero runs, swings, fights and falls, in series of pictures |
| `node e2e/chaos.mjs --help` | Mistreats the game in the browser: keys and mouse at random, windows of every size, a lost keyboard, a server that goes away, a page that is loaded again |
| `cargo xtask bench` | Frames per second and loading times on a quiet computer |
| `node e2e/tools/run-page.mjs --help` | One page in the real Chrome on the graphics chip |

## 7. Platforms

One program for all: the browser version is the same code compiled to WebAssembly. The desktop programs for Linux and Windows are built on
this laptop, those for macOS on a Mac (`.github/workflows/` holds the recipe; nothing is ever pushed by the tools).
Other devices reach the server over plain http, where browsers switch several functions off. The list is in `CLAUDE.md`.
