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
- **Building is the bottleneck.** Six people share eight threads and one build folder. `cargo clippy -p` and `cargo test -p` for your own crates only,
  pure and engine crates never in one command. Nobody builds the page or the whole program (10 minutes for everybody) unless his item says so: the
  integrator plays the joined game in the browser after every round. If a crate of somebody else does not compile for a moment, wait a minute
  and try again; do not repair it. Some crates build on others (`worldgen`, `routes`, `flora`, `ai`), so save only what compiles: add first, remove last.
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
| Nine new enemies (E18) | Done: names, families, `elder()`, worth, all numbers of `enemies.md` §3 and §4 in `enemies.ron`, who comes from which level on in `encounters.ron`. They are not sent before they have a body: `Moment.ready` is `kinds::BODIES` in `crates/enemies` |
| New forms of attack | The data (`Charge`, `Erupt`, `Beam`, `Rooted`, `exposes`, `phase`, `comes`, `stalks`, `armour`, `leash`, `phases`) are read. A strike of the three new forms ends at once until E2 fills it in. `Plan.{opens, roars, fades}`, `Mood::{Rise, Roar}` and `Brain::mark()` exist and nobody uses them yet; `Scene.{gaze, life}` are filled in |
| Tests with whole fights | They run over a list of the three old kinds (`TRIED`, `KINDS`, `BODIES`). Whoever makes a new kind work adds it there |
| A body or a voice of its own | One more entry in `kinds::BODIES` and its arms in `kinds/mod.rs`; entries `<key>`, `<key>-voce`, `<key>-cade` in `audio.ron`. Until then both come from the elder |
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
| A9 | Call `begin` at every start of a game, new or loaded; `happen` for events; `Conversation` for talking; `follow` for the message `Follow`. On `News::Finished` give `quest.worth` as experience and fill the flasks. Save on every `News`. `Climbed`, `Chained`, `Rested`, `At`, `Left` may be reported in every step; `Swung`, `Cast`, `Defeated` exactly once each. `Chained(0)` when the hero touches the ground, `Left` from 45 m away or with the first seed. Keep sending `Rested` while he stays at an altar. The places of the people are `away` and `turn` in people.ron. The stand-in `village` in crates/ui/src/tests.rs belongs to T3 |
| T3 | The module `village` in crates/ui/src/tests.rs and the last lines of pages/character.rs stand in for `ts_quests`: use the real one. After the ending `scheda-senza-doni` is no longer true, because nobody offers quests then |
| A12 | Fill `arenas` in quests.ron in the order of the bits of the lords, then the quest `signori` with its scenes and texts. The tests check that there are enough arenas and that Mirta has a scene for every task |
| E14, K4 | `ts_arsenal::power(id)` is rank I. `power_at(id, level)` gives the numbers of now, `rank_at` the number of dots, `ranks` the next rank and its level. For Pioggia, Corteccia and Sciame the present sentences hold no number that changes with the rank: the page needs one that does |
| E16 | crates/ai/tests/balance.rs casts rank I at every level: use `power_at(id, level)` |
| M3 | The uniform `Light` has 14 rows; `sharp.y`, `.z` and `.w` are free for the wind. A row of its own would be the 15th, and the test of the rows in light.rs has to follow |
| M5 | Nobody writes the wetness of the ground yet: the alpha of the vertex colour is 255 * (1 - wet), straight, because the shader bends the curve itself. `ground()` in crates/flora/src/draw.rs knows `wet` already; then blend less towards (0.30, 0.22, 0.15) there, because the shader darkens wet ground itself. Only shores: with everything wet the ground costs up to 1 ms more. At depth 0 the water has to look like ground with alpha 0. Never read one picture through two samplers (naga refuses it for WebGL2; a test guards ts_materials). The mud pools (`Kind::Pool`) can take `mirrored_forest` |
| All | A native example with `WGPU_SETTINGS_PRIO=webgl2` stops with "12 uniform buffers, limit 11" as soon as a material of the engine stands in it that is not ours: this is old and says nothing about your part |
