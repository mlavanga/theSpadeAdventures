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
  1.5 s (world 1.0, all others 0.5). The program has 1 MB left (ADR-001, 20).
  **The picture has no reserve:** at noon on 26 December Chrome reaches 57.9 pictures a second at full screen here (limit 55), 95 % within 19.0 ms
  (limit 22), but the adaptive quality already gives up 10 to 50 % of the reach for it, and on a hot laptop it is 55.0. Whoever adds something saves as much elsewhere. Nothing may be prepared after the loading screen that stops a picture.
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
| Water, splash | Floods and streams have real water since 26 December, 16:20 (M5): depth, ground below it, trunks and swimming logs mirrored in it (`crates/materials/src/mirror.rs`: a map of all trunks and logs, `water` in surfaces.ron). `Effect::Splash` throws drops, L1 makes it better |
| Symbols | `Symbol::Talk`, `Symbol::Flask` in `ui/src/look`, which `crates/hud` compiles too: only the integrator, E14, K4 and K5 change that folder |

## What finished parts hand on

Requests of builders and reviewers to those who come after them. Read the lines of your item; the reports themselves are not in the tree.

| For | What |
|---|---|
| Q1 | Saving to the disk and *Continua* in the middle of a quest have only been tried without a disk (A9). GUIDA.md does not say yet that altars fill the flasks |
| E16 | From the repair of E9: alone against the scripted player on Medio the Giaguaro falls after 8 to 9 s and strikes 0.28 times a fight (0.69 against somebody new): `patience` and `life` in enemies.ron. `Against::Guards` in crates/ai/tests/balance.rs still fights only the usual guards: draw them with `Guard::who_at` (second seed on Medio at level 1, somebody new: 57 % won with the Trivella, 67 % without). Nobody calls `Guard::who` any more after E17: remove it |
| E16 | crates/ai/tests/balance.rs casts rank I at every level: use `power_at(id, level)`. A hero who keeps running sideways is never hit by a ray (`Beam` has no `lead`), and the charge of the Trivella misses him on Facile and Medio (artifacts/full/E2/after/runners.txt). The Trivella waits at 4.5 m, just where its charge begins, so it charges 0.5 times a fight against near fighters. The scripted player does not aim at enemies who stand open yet. Colosso: `circle: 5.0` against `reach: (7.0, 20.0)` of his charge, see E10 |
| E16 | From E9: the Giaguaro alone against the scripted player strikes only 0.4 times a duel (before 0.7 to 1.1): `patience` and its life in enemies.ron. Lords on Medio, level 4, without helpers, won with near / far weapons: Mapinguari 15 % / 58 %, Colosso 13 % / 58 %, Re della Fangaia 18 % / 22 %. The numbers are yours |
| M4 | crates/materials/src/feet.rs darkens the ground only under a `Body`; a `Person` has none. A shader for figures must also serve `Person`, whose borrowed body is tinted by a cloned StandardMaterial (`Dye` in crates/animation/src/dress/people.rs) |
| All | Journeys are in the game since 26 December, 14:45 (K2): a click on the map, on the compass, or on a place far away, or the key G, and the hero gets there over ladders and vines. Any own key, a wound, or an enemy who knows of him within 20 m (`alone` in hero.ron) ends it, and the display says why. `Travel(place)` asks for one, `Journey` tells about it, both in `ts_contracts`. While enemies are near, a far click does not start one |
| Q1 | Look at one picture of the web build for the shadows of trunks and platforms: since W5 the meshes that throw them hold positions only (a new variant of the shader). Tips on the loading page and GUIDA.md (lines 11 and 83) do not say yet that altars fill the flasks and that the golden sign leads to the next goal of the quest that is followed |
| M3 | The uniform `Light` has 14 rows; `sharp.y`, `.z` and `.w` are free for the wind. A row of its own would be the 15th, and the test of the rows in light.rs has to follow |
| All | A native example with `WGPU_SETTINGS_PRIO=webgl2` stops with "12 uniform buffers, limit 11" as soon as a material of the engine stands in it that is not ours: this is old and says nothing about your part |
| All | Sounds with `late: true` in audio.ron are made after the title in small steps: every new one should have it |
| All | Since 26 December, 14:00: a program built with `--features testhooks` knows two more commands. `{"level":5}` gives the hero a level, `{"summon":["giaguaro_d_ombra",9]}` lets an enemy appear so many metres before him, so nobody waits for an ambush any more. artifacts/full/hooks/try.mjs shows how to use them in the real program (copy the program out of `target/` first). Look at every new enemy there as well: the game lights it otherwise than the examples do |
| G2, Q1, judges | The water after its repair (M5, 26 December, 16:20): every trunk and every swimming log has its picture; it costs indicatively 1.4 to 2.2 ms of the graphics chip at *Medio*, 0.7 to 1.0 ms more than before (artifacts/full/M5/repair/cost.txt). First things to take away if speed is missing: fewer than 10 lookups in `wood_ahead` (surface.wesl), or no logs, at low quality. Without a picture on purpose: stones, hanging vines, the stubs of logs |
| Q1 | Since 26 December, 14:00, a click or a tap on the compass sends the hero to the golden marker (`compass.rs`: a transparent part `press`, only there while there is a goal), and a line below the compass says "In viaggio · 245 m"; it gives way as soon as he aims at an enemy. The map sends him as well. Tried with the pointer in the real program (artifacts/full/K2/travel.mjs), never yet with a finger |
| E16 | `ts_enemies` tells the director the family that the followed quest asks for (`wanted` in encounters.ron works now) |
| E16 | From E10 and its review: the three lords are in the game (`crates/enemies/src/boss.rs` when he wakes up, calls for help, heals and falls; their look is in `guise.rs`). These numbers still stand in boss.rs and belong into enemies.ron or encounters.ron: he heals a tenth of his life a second (`HEALS`), comes 60 m before the rim of his arena (`COMES`), throws back within 6 m (`ROARS`), at most 3 helpers (`HELPERS`), quiet after his fall (`RESTS`). An arena is a circle of **18 m** (`Place::ARENA`), not the 24 m of world.ron, and has to stay smaller than 0.8 of the leash of its lord (19.2 m), or he gives up inside of it. Fought by a script with real keys at level 10 on Facile (it never lost): Mapinguari 780 of 1631 life in 58 s (Toro), Re 400 of 1450 in 28 s (Iara), Colosso 1090 of 1958 in 27 s (Ambra) |
| E16 | Trial of a lord in his real arena with real keys: `tools/invisible.sh node artifacts/full/app/lord.mjs FOLDER mapinguari\|colosso\|re [hero] [level] [seconds until blows by command]` (all three seen on 26 December from the warning to the saved fall, no error; sheets in artifacts/full/app/lord-*/sheet.jpg) |
| Q1 | GUIDA.md does not know what has come since 24 December. In *Tastiera*: `\| H \| Bevi la Linfa e curi le ferite \|`, `\| G \| Vai da solo alla meta della bussola \|`, `\| M, C \| Apri la mappa o la scheda dell'eroe \|`; below it: "Puoi dare a ogni comando un altro tasto: **Opzioni**, sezione **Tasti**. Scegli il comando e premi il nuovo tasto. Se serve già a un altro comando, i due si scambiano i tasti." Then journeys (a click on the map or the compass), a short part on the options (**Visuale calma**, large **Testi**, volumes of musica, foresta and effetti, hints again), the ranks of the superpowers, the two stars over an enemy (yellow: he strikes in a moment, dodge; azure: he stands open, every blow counts double), jaguar, drill robot and root troll, and the three lords with the marks of their phases |
| Q1 | `click()` of e2e/play/player.mjs waits for two frames between moving, pressing and letting go since 26 December, 18:10, and the test hooks know G, H, M, C, J, L and F5 as well. The quality stands in the section *Immagine* of the options now |
| E16, Q1 | The camera of the lords' fights is new since 26 December, 18:00 (E14): one can run away from them, and the hero is hidden for at most half a per cent of the time. `tools/invisible.sh node artifacts/full/app/flee.mjs FOLDER mapinguari\|colosso\|re [hero] [level]` runs away and prints the distance every half second |
| Q1 | The options have sections since 26 December, 19:20 (K4): *Gioco*, *Immagine*, *Suono* and *Tasti* (every key can be changed); `Mostra di nuovo` brings the hints back, also in the main menu right after the start. In the menus Enter, Esc and the arrows always keep their usual meaning, whatever keys the player has chosen |
| All | Movements blend by `Passage` and `Way` in crates/animation/src/motion.rs since 26 December, 19:05: a joint keeps to one way round while one movement goes over into the next. Whoever adds a blend of his own uses them, or the joint may jump to the other side in the middle |
| All | In a pause, a conversation or after a defeat nothing trembles any more (26 December, 18:05): whoever draws something between two steps of the rules needs a system in `FixedFirst` that also runs while the game stands still, or the thing is shown again and again between its last two places (`rest` in crates/player/src/motion.rs, crates/combat/src/shots.rs and crates/enemies/src/shots.rs) |
| All | The budget of the forest (250 draw calls, 600 000 triangles) holds from every platform and vine since 26 December, 21:00 (W7), also with the lens that is still open after a flight: at most 245 and 585 202. Everything solid throws the shade of the second level (`shade`, `wood_casts` in world.ron), so no shade moves when the picture close by changes. `cargo test -p ts_world -- --nocapture cheap_enough` turns on the dearest spots. Whoever measures: keep `stream.sent` at its real value, a large one hides about 25 draw calls; turn twice all the way round, because blocks keep their finer level for a while. Heavy things (engine, pile of logs) follow the slope and sink in until no light falls through below them (`Thing::soles`, `let_sink` in crates/flora/src/planter.rs): a new one says where its soles are |
| All | The quest `signori` is in the game since 26 December, 20:35 (A12). What the forest says at the arenas is in quests.ron (`lords`). New conditions for scenes in people.ron: `JustWon` (the story is won and Mirta has not talked to him since; her finished lesson `passi` counts 1 afterwards), `New(quest)`, `Lords(n)`, `Lives(lord)`, `Fell(lord)`; answers may have conditions as well |
| Q1 | GUIDA.md: the three lords have a quest. Mirta asks for it once the first seed is found, and again after the ending; whoever asks her hears how each of them fights |
| Q1, judges | The whole game by touch alone: `tools/invisible.sh node e2e/touch/play.mjs --screen phone,tablet,small` (Chrome) and `e2e/touch/emulator.sh node e2e/touch/play.mjs --app <apk with test hooks> --screen phone --out <folder>` (the virtual phone; page or app and the tree have to be of the same state, because the script reads the texts of its tree). The usual step `save` counts only a save after its own click since 26 December, 21:00, and nobody clicks beside a ladder that Enter offers |
| All | The window of the app goes around the hole for the camera since 26 December, 21:15 (N1), and nothing to read or to press stays under it. `crates/app/src/hole.rs` asks Android twice a second where the hole is. If a text, a picture, a `Pad` or a button would lie there, its whole corner of the display or of the page moves towards the middle, only by its margin. That works for whatever hangs at the edge with `PositionType::Absolute` and `left` or `right` in pixels. A shift by `UiTransform` does not count while it changes, and counts once it has stood for 0.05 s. What hangs nowhere and is only shifted about from a negative `left`, like the arrow to an enemy, goes around the hole. With the hole of the Galaxy S26 Ultra no page moves; in the fight with a lord and on a journey the upper left corner goes 14 pixels to the right, because hints stand lower there |
| Q1, judges | To try a hole anywhere: the test hook `{"holes":[[0,181,37,203]]}` on a screen of 832 x 384 points (the S26 Ultra). `state.hidden` has to be empty except while a hint glides in or out. What a phone does to the app (calls, two apps, little memory, other sizes of letters, a server for sound that ends) was tried on the virtual phone: `artifacts/full/N1/life.txt` |
| All | The sound opens another device by itself when the present one falls silent for two seconds (headphones, a sound server that starts again): `Device` in crates/audio/src/native.rs |
