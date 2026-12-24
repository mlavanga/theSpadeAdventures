# The full game (M2 to M7): what every builder and reviewer has to know

The base game is finished (tag `base`) and in the owner's hands. Now it becomes the full game: a world of 700 m with five zones, twelve kinds of
enemies, three lords, a village with people and quests, a map, better light, water. The owner asks for an "extremely realistic" picture, for a
game that is fluid and nice to play, and for one that runs on many computers. Judge your own work as a demanding player would.

- **Where.** The repository root of this work is the folder `artifacts/wt` of the project, a git worktree on the branch `full-game`. Your
  shell starts there (look with `pwd`: it ends in `artifacts/wt`; if not, begin every command with `cd <that folder>;`, with a semicolon).
  Stay there and write only there, because cargo takes the build folder from the current folder. The folder two levels up holds the finished
  base game, which the owner plays: read there if you must, never write.
- **What to read.** First `docs/design/README.md`; where a design says something else, that page wins. Then your design: the row of your item and
  every section that it names. Then the code that you change. The plan and the specification only where these refer to them.
- **The Ground is done** (below): all shared types exist. Nobody touches `crates/core`, `crates/contracts`, `crates/collision`, `crates/app`,
  `bins/thespade` or the root `Cargo.toml` unless his item names them. Whatever is missing there goes into `contractRequests`, with a local stand-in.
- **The game stays playable.** After every item it starts, plays and saves, and old games load. What is only half there stays switched off.
- **Time.** The game has to be finished on 25 December in the evening. Upper limits: 75 minutes to build, 15 to review, 30 to repair. At the limit hand over what works and
  say what is missing. Begin with what a player notices most. No experiment, measurement or test that cannot change a decision.
- **Building.** About ten people share eight threads. `cargo clippy -p` and `cargo test -p` for your own crates only, pure and engine crates never
  in one command. Nobody builds the page or the whole program (10 minutes for everybody) unless his item says so: the integrator plays the joined game in
  the browser. If a crate of somebody else does not compile for a moment, wait a minute and try again; do not repair it. Some crates build on others
  (`worldgen`, `routes`, `flora`, `ai`), so save only what compiles: add first, remove last.
- **Two build folders.** `.target-2` is a copy of `target` with the engine compiled already. If cargo says "Blocking waiting for file lock on build directory",
  do not stand in line: stop it and give the same command to the other folder, `. ~/.cargo/env; CARGO_TARGET_DIR=$PWD/.target-2 cargo test -p ts_x -j 3`. This is the
  one exception to rule 3 of `CLAUDE.md`; all other rules hold there too (never clean, no other features, no other folder of your own). Bundles for
  the browser (`cargo xtask build-web`) and checks for wasm32 stay in `target`.
- **Pictures.** Most crates have an example that makes pictures of their part, and `cargo run -p thespade --example view -- <folder> [hero]` shows
  the whole game without a window. For a browser or the desktop program use `tools/invisible.sh <command>`. Look at your pictures yourself, in full
  size, beside those from before your change. Keep only pictures that prove something, in `artifacts/full/<item>/`.
- **Limits.** Chrome on this laptop: 250 draw calls with shadows and 600 000 triangles for the forest, 60 more calls for figures, effects and display,
  3 ms of rules per step, 2 ms of building meshes per frame. Loading at most 20 s cold and 8 s warm; every part of the full game together may add
  1.5 s (world 1.0, all others 0.5). The program has 0.6 MB left. Nothing may be prepared after the loading screen that stops a picture.
  Timings while others work are indicative: say so, and spend no more than ten minutes on them.
- **WebGL2 is the floor**, other devices use plain http, and Safari, Windows and macOS have to work as well (plan §0.3). WebGL2 promises only
  12 uniform buffers per shader stage and 16 textures: no material may need more than 11 and 15 in all, those of the engine included
  (`WGPU_SETTINGS_PRIO=webgl2` makes a native example refuse to start otherwise).
- **The next one is one entry more** (plan §0.4): the next enemy, place, quest, key or thing in the forest is a row in a data file wherever that is possible.
- **Texts** come with the item that shows them, in correct Italian, in the words of the design; a test refuses texts that nobody asks for.
- **Reviewers** read the code and the pictures, run the one test that counts, and name only what a player or the next builder would really
  suffer from. Blocker and major are for real defects. Do not repeat what the report shows with its result.
- **Small debts.** `docs/BACKLOG.md` lists small defects of the base game by crate. Take those of your crate along if they fit your item and cost
  little, and name them in your report; the integrator strikes them out.
- Report honestly what you saw, ran and skipped.

## What the Ground has left for you

Everything in `docs/design/README.md` §2 exists. Where the code differs from a design, the code holds:

| Part | State |
|---|---|
| Nine new enemies (E18) | Done: names, families, `elder()`, worth, all numbers of `enemies.md` §3 and §4 in `enemies.ron`, who comes from which level on in `encounters.ron`. They are not sent before they have a body: `Moment.ready` is `kinds::Ready` in `crates/enemies`, the kinds whose file has been read |
| New forms of attack | Charge, eruption, ray, openings (`exposes`), `armour` and `Rooted` work in `ts_ai` since E2. Still open there: `phase`, `comes`, `stalks`, `leash`, `phases` (E9). In `crates/enemies` nothing of it is drawn or felt before E17 |
| Tests with whole fights | They run over a list: `TRIED` in crates/ai has the nine kinds without the lords, `KINDS` and `BODIES` the three old ones. Whoever makes a new kind work adds it there |
| A body or a voice of its own | Body (since E4): its arms in `kinds/mod.rs`, then `cargo run -p ts_enemies --example bake -- <key>` (again after every change of the model; a test compares the two), its entry in `kinds::BODIES` last. Before that `ts_enemies::try_on` shows the body in an example that takes the file in by `#[path]`; the steps stand at the top of crates/enemies/src/lib.rs. Voice: entries `<key>`, `<key>-voce`, `<key>-cade` in `audio.ron`. Until then both come from the elder |
| Saved game | Version 3 is final, with its sample. Nobody changes `crates/save` before K9 |
| Coats of the surfaces | `assets/data/surfaces.ron` and `crates/materials/src/coat.rs` |
| Only what is near (W1) | `Solids::capsules_in` is used by enemies, camera and ladders |
| Keys | `KeyHeard` also says `is_free`: false for a key that nobody may take. `Intent.{heal, travel}` and `FrameInput.panel` exist, nobody fills them yet |
| Quality *Ultra* | Is *Alto* until R3; the options show it only if `Offers.ultra` |
| Prompt for people | `invio-parla = Parla`; A8 turns it into "Parla con Mirta" with `names::person` |
| Water, splash | `Surface::Water` looks like mud until M5; `Effect::Splash` already throws drops, L1 makes it better |
| Symbols | `Symbol::Talk`, `Symbol::Flask` in `ui/src/look`, which `crates/hud` compiles too: only the integrator, E14, K4 and K5 change that folder |

## What finished parts hand on

Requests of builders and reviewers to those who come after them. Read the lines of your item; the reports themselves are not in the tree.

| For | What |
|---|---|
| A8 | For the hints of the first lesson look for the quest `LESSON` in `ts_quests::open()` and ask it for `what()`. `Open::says` also needs `potere_uno` and `potere_due` for the two tasks with the superpowers, or a placeholder is shown. `ts_quests::followed` says what the compass shows (`Progress::follows` alone does not). For a chain of vines (`What::Chain`) the nearest vine is often the one just used: point to one that is still missing. `Goal::Places(names, bits)` is the nearest landmark without its bit; nobody uses it before A12. The grounds behind the compass and the enemy's name are darker since R2 (0.88 and 0.84): the sky towards the sun is nearly white now |
| A8 | From A9: ts_story writes no banner for a new or finished quest, because ts_hud compares `errands` itself. During Mirta's lesson the compass still points to the seed. The texts about altars in hud.ftl do not say yet that they also fill the flasks |
| Q1 | Saving to the disk and *Continua* in the middle of a quest have only been tried without a disk (A9). GUIDA.md does not say yet that altars fill the flasks |
| T2 | From T1: `Fingers.stick` is in logical pixels of the window, so divide by `UiScale` before it goes into `px()`. A pad has to be visible to be found; its round shape and the 8 dp around it come from its `ComputedNode`. A finger keeps the control on which it went down: after the button of the weapon has changed its `Pad`, `Fingers.pads` names the old one until the finger lifts |
| T4 | From T1: artifacts/full/T1/fingers.mjs drives the real page with touch events and can be used again. The emulated phone has to fit on the invisible screen (density 2 in a window of 950 x 540 works for 915 x 412), or Chrome does not ask the page about every touch and mouse clicks appear after taps. Playwright's `evaluate` counts as a gesture of the player and wakes the sound: use CDP `Runtime.evaluate` with `userGesture: false`. Never tried yet: the whole game with fingers, touches in the app, the lock of the landscape, the S Pen |
| T3 | The module `village` in crates/ui/src/tests.rs and the last lines of pages/character.rs stand in for `ts_quests`: use the real one. After the ending `scheda-senza-doni` is no longer true, because nobody offers quests then |
| T3 | Two tips of the loading page in ui.ftl are out of date (from A9): `consiglio-altari` does not say that altars also fill the flasks, `consiglio-bussola` speaks of the next Seme Antico, but the golden sign leads to the next goal of the quest that is followed |
| A12 | Fill `arenas` in quests.ron in the order of the bits of the lords, then the quest `signori` with its scenes and texts. The tests check that there are enough arenas and that Mirta has a scene for every task |
| K4 | The key of the pause that players can change is P, Esc always pauses. Until W7 has changed the order in crates/core/src/controls.rs, `Control::keys()` names Esc first |
| E14, K4 | `ts_arsenal::power(id)` is rank I. `power_at(id, level)` gives the numbers of now, `rank_at` the number of dots, `ranks` the next rank and its level. For Pioggia, Corteccia and Sciame the present sentences hold no number that changes with the rank: the page needs one that does |
| E5, E6, E7 | The whole fights in crates/enemies/src/trials.rs run over `kinds::BODIES`, so a new body also enters all slow tests; kinds that cannot walk would not pass them. A list of its own for these fights is E17's |
| E5, E6, E7 | From the repair of E4: model code takes angles, powers and rotations from crates/enemies/src/maths.rs (`libm`), never from the platform; a test fails otherwise. No decision about a shape may hang on the last digit (a border that runs exactly through a point, two diagonals of the same length): the test on four simulated computers finds such places |
| E17 | From the review of E9: `*wild = Wild::new(seed)` at every `Respawn` (ambush.rs, about lines 66 and 72) also forgets whom the hero has met, so after every fall new kinds come three times as often: begin anew but keep `met` (look what crates/ai offers for it). And a hard blow on somebody who rises or roars must not show a stagger: `Brain::stagger` does nothing then, so begin `Deed::Stagger` only if the brain is in `Mood::Reel` afterwards (foes.rs, about line 346) |
| E17 | In crates/enemies/src/foes.rs, after `Brain::step`: raise `conditions.exposed` to at least `plan.opens`; keep `conditions.guarded` up while `brain.is_guarded()` and the enemy is not exposed, and let no stun through then. When `plan.blow` meets a hero with `conditions.untouchable > 0.0`, call `foe.brain.dodged()`: the brain cannot know it, and without it only a roll out of the way opens an enemy, not a roll through the blow. The signs: ring and end of the ray from `Brain::mark()`, which stands still from 80 % of the warning on; the ray starts at feet + (species.eyes + 0.15) upwards + 0.6 * radius forwards and burns from 35 % of the strike to its end |
| E17 | From E9, not compiled yet. crates/enemies/src/ambush.rs, `ambush()`, before `wild.director.step(...)`, so that nobody is ambushed in the village: `let refuge = realm.places.landmarks.iter().find(\|landmark\| landmark.name == encounters().refuge); wild.director.spare(refuge.map(\|landmark\| (landmark.center, landmark.radius)));`. `guard()`, after the check of `strength`: `let kind = duty.who(post.here + post.fallen, game.0.difficulty, &ready.0);` instead of `duty.kind` for species(), rise() and appear(). What a quest asks for comes twice as often: `wanted: ts_quests::followed(&game.0).and_then(\|quest\| match quest.what() { ts_quests::What::Defeat(family, _) => Some(family), _ => None })` (ts_quests into the Cargo.toml of the crate; it is a crate of ours). Kinds with `Comes::Rises { ring, lasts }` come out of the ground around the hero at `ring` (beside(), also in his sight); `Brain::new` without a post starts them in `Mood::Rise`, `brain.share()` runs from 0 to 1 for the picture. `plan.fades` is the veil of the Giaguaro |
| E10 | From E9: a lord is a brain with its post in the middle of the arena; call `brain.alarm(hero)` when he enters the circle or strikes it. `plan.roars` is Some(0) when the fight begins, Some(1) and Some(2) for a phase (push, helpers: `species(kind).helpers(phase, difficulty)`). Heal it to full life in `Mood::Return` and `Mood::Guard`: only a whole lord begins anew |
| E10 | See E9: try the charge of the Colosso in an arena of its size. He waits at 5 m but his charge begins at 7 m, so the way to beat him (let him run into a pillar) comes up once in 95 s: E16 changes the numbers |
| E10 | The music of the lords (E15) is ready and plays while `BossFight(Some(entity))` names a lord with life left; the entity needs `Enemy`, `GlobalTransform` and `Life`. Write `None` when the fight is over |
| E16 | crates/ai/tests/balance.rs casts rank I at every level: use `power_at(id, level)`. A hero who keeps running sideways is never hit by a ray (`Beam` has no `lead`), and the charge of the Trivella misses him on Facile and Medio (artifacts/full/E2/after/runners.txt). The Trivella waits at 4.5 m, just where its charge begins, so it charges 0.5 times a fight against near fighters. The scripted player does not aim at enemies who stand open yet. Colosso: `circle: 5.0` against `reach: (7.0, 20.0)` of his charge, see E10 |
| E16 | From E9: the Giaguaro alone against the scripted player strikes only 0.4 times a duel (before 0.7 to 1.1): `patience` and its life in enemies.ron. Lords on Medio, level 4, without helpers, won with near / far weapons: Mapinguari 15 % / 58 %, Colosso 13 % / 58 %, Re della Fangaia 18 % / 22 %. The numbers are yours |
| K6 | crates/animation/src/dress/people.rs gives the two shadows to the nearest people, also behind the camera: the ones in the picture need them first (review of A4). Planted feet for turning on the spot exist (`Motion::plant` in motion/feet.rs), switched on only for people |
| M4 | crates/materials/src/feet.rs darkens the ground only under a `Body`; a `Person` has none. A shader for figures must also serve `Person`, whose borrowed body is tinted by a cloned StandardMaterial (`Dye` in crates/animation/src/dress/people.rs) |
| K2 | `travels: true` in assets/data/map.ron switches the map on for journeys; the hint appears by itself |
| W7 | The 20 names of places are in assets/i18n/it/gioco.ftl already; a new or renamed place needs one there, or its raw key stands on the map. The seed in large.ron (20061232) keeps all ten rules of `Routes::rules`. After every change of the map: `cargo run -p ts_routes --example seeds -- [how many] [first seed] [map.ron] [ways]` (reads the file at run time; `ways` skips the forest). Do not move the places 18 (sorgente) and 19 (guado) towards the stream: their platforms stand at a fixed spot. The real swings on all vines (bins/thespade/tests/routes.rs) and the tests of ts_flora on the final map are yours. Two more places named in assets/data/audio.ron are muddy: `luogo-fangaia`, `luogo-isola` |
| W7 | `MAP` in crates/core/src/progress.rs: after a change in this crate everybody compiles everything anew, so change it once, late, and **in the same minute make a second change for the integrator** that has waited for this moment: in crates/core/src/controls.rs `Self::Pausa => &["KeyP", "Escape"]` (the first key is the one that players can change; Esc always pauses), and in the test of crates/ui/src/look/keyboard.rs the label expected for `Pausa` becomes "P" instead of "Esc" (`cargo test -p ts_core`, then `cargo test -p ts_ui keyboard`) |
| W7 | Only if you take another seed or move a place (review of W3, no rule tells you): on 14 of 50 seeds the ladder of the great tree hangs right in front of a vine (20061236, 47, 50, 52, 53, 54, 56, 58, 61, 63, 65, 70, 71, 75); and the ways do not go around an arena when a place lies behind it |
| W7 | From A9: the people look for a free place by themselves, but nobody has seen them on the new map. Look at the start once with every hero |
| W7 | From W5 and F2: on the 700 m map about 22 000 triangles are left in the worst view (Tana, near (-2, -240)); `cargo test -p ts_world -- --nocapture cheap_enough` prints what it consists of. `Cut::Plain` instead of `Cut::Close` in `Pen::shoot` gives back about 10 000. `stream.keep` is 150 in large.ron and may stay so. artifacts/full/F2/tools takes comparable pictures of the forest without waiting for cargo |
| M5 | From W5: near the camera floods and streams are meshes with `Surface::Water`, pools stay `Surface::Mud`: up to 60 m times `Detail::reach`, that is 40 m at Basso, 30 m in the weakest row of Automatica and 96 m at Alto. There the change must not be seen. Beyond, water and mud are part of the mesh of the ground, with alpha 0 (wet) and a corrected tint (`Parts::join`, `MUD_AS_GROUND` in crates/flora/src/draw.rs). The colours of the water are still tints for the material of mud: if you give them another meaning, the coarsest level still needs tints |
| W7 | From the review of W5, only if there is time: with *Alto* on the 700 m map up to 44 blocks at the far end (from 80 % of the view on) come late while the view distance rises, so pale trees appear in the haze; and a vine changes its shape visibly at 45 m times `Detail::reach`, because the coarse mesh (`GrabVine::rope`) draws other random numbers than the fine one: the same braid, flowers and leaves with fewer corners would not jump |
| Q1 | Look at one picture of the web build for the shadows of trunks and platforms: since W5 the meshes that throw them hold positions only (a new variant of the shader). Tips on the loading page and GUIDA.md (lines 11 and 83) do not say yet that altars fill the flasks and that the golden sign leads to the next goal of the quest that is followed |
| M3 | The uniform `Light` has 14 rows; `sharp.y`, `.z` and `.w` are free for the wind. A row of its own would be the 15th, and the test of the rows in light.rs has to follow |
| M5 | Nobody writes the wetness of the ground yet: the alpha of the vertex colour is 255 * (1 - wet), straight, because the shader bends the curve itself. `ground()` in crates/flora/src/draw.rs knows `wet` already; then blend less towards (0.30, 0.22, 0.15) there, because the shader darkens wet ground itself. Only shores: with everything wet the ground costs up to 1 ms more. At depth 0 the water has to look like ground with alpha 0. Never read one picture through two samplers (naga refuses it for WebGL2; a test guards ts_materials). The mud pools (`Kind::Pool`) can take `mirrored_forest` |
| All | A native example with `WGPU_SETTINGS_PRIO=webgl2` stops with "12 uniform buffers, limit 11" as soon as a material of the engine stands in it that is not ours: this is old and says nothing about your part |
| All | Sounds with `late: true` in audio.ron are made after the title in small steps: every new one should have it |
| L1, K2 | A rush by a superpower through deep water throws no drops, a roll does: `splash()` belongs into `rush()` in crates/player/src/motion.rs (review of W6) |
