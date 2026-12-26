# The full game: one plan out of five designs

24 December 2026, for everybody who builds M2 to M6. Read this page first, then your design: `world.md` (items W), `picture.md` (C, R, M, F, H, L, G1),
`enemies.md` (E), `adventure.md` (A), `movement-and-shipping.md` (K). **Where a design says something else, this page wins.**
Nothing was built, started or measured for this page. What it says about the code was looked up in the crates of the finished base game (`62a8918`).
**[code]** marks a place where a design was wrong about the code. All minutes are estimates.

- One integrator writes all shared types in one go, the **Ground** (§2). Then up to six places work side by side for eight more waves (§3).
- The owner sees people in the village after wave 2, the large world and the first new enemy after wave 3, journeys after wave 4, water and bosses after wave 5.
- After wave 6 the game is complete: **27 December**. Waves 7 and 8 bring everything else: **29 December**. §4 says what goes first if time runs short.

## 1. Where the designs clash, and what holds

| # | Clash | Decision | Why |
|---|---|---|---|
| 1 | A0, C1, E1, K0 and W0 all want to be the first step, W1 wants three crates at once, R1 moves a data file that others read | All of it is one item, the **Ground**, by the integrator. Afterwards no builder touches `crates/core` or `crates/contracts`; W7 only raises `MAP` | They change the same files, and version 3 of the saved game is made only once |
| 2 | **[code]** E1 brings `has_beaten(EnemyKind)`, but the bosses get their names only in E18 | The nine names come with the Ground. Until a kind has numbers, body or sounds of its own, it borrows those of its `elder()`. E18 brings the numbers | Without the names E1 does not compile |
| 3 | **[code]** `Looks::next` (`enemies/src/looks.rs`) paints a surface and builds a model for **every** `EnemyKind`; E18 does not list this file | Ground: only kinds with a body of their own are made, the others wear the one of their elder. Slow tests that go through `EnemyKind::ALL` do the same | Nine names alone would delay the title and make the tests of the crate about four times as long |
| 4 | Old games on the new map: `adventure.md` moves `place` and `altar` in the step to version 3, `world.md` when a game begins | `Progress.map`; W6 moves the hero when a game begins | A step of `ts_save` knows no altars, and the map changes after version 3 exists |
| 5 | `adventure.md`: `sound_progress` drops unknown quests and steps | `ts_save` only drops double names and limits `sap` to 5; `ts_quests` passes over what it does not know | `ts_save` is part of the server too and knows only `ts_core` |
| 6 | At home: radius + 40 m (enemies) or the radius alone (world) | Within the radius of the landmark, but at least `home_reach` (65 m, exists). E9 | 65 m as today on the old map, the whole zone on the new one, no switch |
| 7 | No ambush in the whole zone of the village (world), but Toro's bell warns of ambushes within 90 m (adventure): it would never ring | No ambush inside `luogo-villaggio` (E9). The bell warns up to 70 m beyond its edge (A10) | Else the reward of a quest does nothing |
| 8 | Pillars of an arena: 0.7 m thick (world) or at least 1.2 m (enemies) | 0.7 m is the radius: 1.4 m thick, 5.5 m high (W4) | The Colosso is beaten by making him run into one |
| 9 | `crates/flora` is wanted by W4, W7 to W10, F1 to F4 and M5 | The order of §3: F1, W4, F2, W7, F3, F4, M5, W8, W9, W10 | F1 is short and wins chip time; without W4 there is no large world |
| 10 | F2 and W2 both change `looks` and `habits` in `world.ron` | W2 moves them to `flora.ron` in wave 0; F2 and W9 edit only that file | Two people in one file |
| 11 | **[code]** `world.md` gives W4, W8 and W9 only `crates/flora` for new things | They own `crates/worldgen` as well | `Kind` stands in `worldgen/src/data.rs` |
| 12 | **[code]** R1 moves `coats` to `surfaces.ron` and `crates/quality/src/coat.rs` | To `surfaces.ron` and `crates/materials/src/coat.rs`, in the Ground, with `serde` and `ron` in its `Cargo.toml` and with the test in `flora/src/props.rs` that reads `graphics.ron` | Only `ts_materials` reads `coats`; else R and M share a crate |
| 13 | `enemies.md` lets five builders into `crates/enemies` at once, each in his own file | One after the other: E18, E4, E17, E5, E7, E6, E10, E12, E13, E11, E8 | `clippy --all-targets` also compiles the unfinished file of the neighbour |
| 14 | **[code]** E18 puts in all texts at once | Every text comes with the item that shows it: names of the arenas with W7, lines of the bosses with E10 in `hud.ftl`, the note about *Ultra* with K4 | The test `no_text_is_superfluous` fails for a text that nobody asks for |
| 15 | **[code]** W6 adds `wade` to `hero.ron` with `crates/player` alone | W6 owns `crates/traversal` as well | `traversal/src/tuning.rs` refuses fields it does not know |
| 16 | Music of the bosses: `capo` or `boss` | `boss` | The other moods in the code are `title`, `roam`, `fight`, `fallen`, `victory` |
| 17 | Splash and steps in water: wanted by two designs, in no item | W6 sends the splash of the hero, E10 that of enemies, L1 draws it, E15 makes the sound of steps | Everything needs an item |
| 18 | Ways through water: 1.5 times the cost (world), closed below 1 m (movement) | K1 takes 1.5 from `Solids::water`; nothing is closed | W2 never makes water deeper than 0.9 m |
| 19 | A journey keeps 5 m away from the circle of a living boss (enemies); movement does not know it | K2 does it, and ends a journey by `Hunted` | Else a click on the map wakes a boss |
| 20 | Altar lights twice as high (adventure), hidden beyond 120 m (world); a lamp on every ladder: 11 today, 99 on the new map | A10: both for the altars; only lamps within 60 m, in one mesh | The view ends at 117 m, and 3 draw calls are allowed |
| 21 | The map page is planned for 308 m | A7 takes the size from the ground, writes zones larger (`Landmark::is_zone`) and names only places that were found | 728 m with 22 names |
| 22 | A place inside a zone: two landmarks at once | Zones come first in the list. `ts_story` finds both (checked). Music takes the first one that has a score (A2) | Nothing else has to change |
| 23 | **[code]** M4 tells hair by the name of its mesh | By its area in the picture of `flesh`; H1 writes down where that is | `tailor.mjs` joins hair into `flesh`; one more mesh costs a draw call per figure |
| 24 | **[code]** C1 adds `Quality::Ultra` without `crates/quality` | Ground: `Ultra` is the same as `Alto` until R3, and the options hide it while `Offers.ultra` is false | `director.rs` has two complete matches on `Quality` |
| 25 | `ui/src/look` lies in `crates/ui`, but `crates/hud` compiles it too (`#[path]`), and A6 and A8 run at the same time | Only the Ground, E14, K4 and K5 change it; A6, A7 and A8 leave it alone | In the waves of those three nobody else has `hud` or `ui` |
| 26 | Title: 1.9 s are left with a full cache; every part adds some | World 1.0 s, everybody else together 0.5 s. People, Mirta and new sounds load after the title. M3 makes the map of the light shafts finer (256 to 512 points) only if it fits | Limit 8 s |
| 27 | Program: 16.4 of 17 MB, and every part adds some | E4 also bakes the three bodies of today, so that their code leaves the web program | 0.6 MB were left for all; since 26 December the limit is 18 MB and 1 MB is left (ADR-001, 20) |

## 2. The Ground: all changes to `crates/core` and `crates/contracts`

The integrator alone, two commits. **First (30 min):** `crates/core`, `crates/collision`, `Ladder` in `routes` and `flora`, `coats`. Then W2, F1 and K1 start: their crates do
not know `ts_contracts`. **Second:** the rest. `W:` who writes, `R:` who reads; it goes into the comments of the code.
Derives that are not shown follow the neighbours in the same file (`Clone`, `Copy` where it is possible, `Debug`).

```rust
// crates/core/src/cast.rs
keyed! { EnemyKind { // after the three of today
    GiaguaroDOmbra = "giaguaro_d_ombra", SentinellaTrivella = "sentinella_trivella", TrollDelleRadici = "troll_delle_radici",
    PiantaCarnivora = "pianta_carnivora", TorrettaLaser = "torretta_laser", TrollDiPietra = "troll_di_pietra",
    Mapinguari = "mapinguari", ColossoDisboscatore = "colosso_disboscatore", ReDellaFangaia = "re_della_fangaia" } }
impl EnemyKind {
    pub const fn family(self) -> Family;  // Mostro: Giaguaro, Pianta, Mapinguari. Robot: Trivella, Torretta, Colosso. Troll: Radici, Pietra, Re
    pub const fn is_boss(self) -> bool;
    pub const fn elder(self) -> Self;     // the kind of today in its family, from which it borrows what it does not have yet
}
keyed! { PersonId { Mirta = "mirta", Ambra = "ambra", Toro = "toro", Iara = "iara", Zeno = "zeno" } }
impl PersonId { pub const fn hero(self) -> Option<HeroId>; }  // and From<HeroId> for PersonId

// crates/core/src/controls.rs, new
keyed! { Control { Avanti = "avanti", Indietro = "indietro", Sinistra = "sinistra", Destra = "destra", Azione = "azione",
    PotereUno = "potere_uno", PotereDue = "potere_due", Schiva = "schiva", ArmaUno = "arma_uno", ArmaDue = "arma_due", Cura = "cura",
    Viaggio = "viaggio", Mappa = "mappa", Scheda = "scheda", Pausa = "pausa", Schermo = "schermo" } }
impl Control { pub const fn usual(self) -> &'static [&'static str]; }  // DOM codes of crates/input/src/keys.rs; new: KeyH, KeyG, KeyM, KeyC
pub struct Bound { pub code: String, pub label: String }               // Clone, Debug, PartialEq, Serialize, Deserialize
impl Settings {
    pub fn code_of(&self, control: Control) -> &str;
    pub fn control_of(&self, code: &str) -> Option<Control>;           // chosen keys first, then usual ones that nobody has chosen
    pub fn bind(&mut self, control: Control, key: Bound);              // a key that is taken swaps with the other control
}

// crates/core/src/progress.rs
pub const MAP: u32 = 1;                    // 2 with W7; Progress::new sets `map` to it
keyed! { Quality { .., Ultra = "ultra" } } // the last one   W: ts_ui   R: ts_render, ts_quality
pub struct Errand { pub name: String, pub step: u8, pub count: u32 }   // Errand::DONE = 255
pub struct Progress { ..,
    pub map: u32,                          // W: ts_player, after moving a hero   R: ts_player
    pub bosses_defeated: u8,               // W: ts_combat   R: ts_enemies, ts_ui, ts_story, ts_player   bits: Mapinguari 0, Colosso 1, Re 2
    pub errands: Vec<Errand>,              // W: ts_story    R: ts_hud, ts_ui, ts_audio, ts_rules
    pub follows: Option<String>,           // the same
    pub sap: u8 }                          // flasks of Linfa, the same
impl Progress { /* has_beaten(&self, EnemyKind) -> bool, beat(&mut self, EnemyKind), errand(&self, &str) -> Option<&Errand>, has_finished(&self, &str) -> bool */ }
pub struct Settings { ..,                  // W: ts_ui
    pub keys: BTreeMap<String, Bound>,     // only what differs, by Control::key()   R: ts_input, ts_hud, ts_ui
    pub music: f32, pub ambience: f32, pub effects: f32,  // 1.0   R: ts_audio
    pub is_calm: bool,                     // R: ts_camera, ts_hud
    pub has_large_texts: bool }            // R: ts_ui, ts_hud

// crates/contracts/src/flow.rs, battle.rs
Phase::Talking                             // the world stands still   W: ts_story   R: ts_ui, ts_audio
#[derive(Resource, Default)] pub struct BossFight(pub Option<Entity>);  // W: ts_enemies   R: ts_hud, ts_audio, ts_camera
#[derive(Resource, Default)] pub struct Hunted(pub Option<f32>);        // metres to the nearest enemy that knows of the hero   W: ts_enemies   R: ts_player

// player.rs
Intent { .., pub heal: bool, pub travel: bool }                         // W: ts_input   R: ts_story (heal), ts_player (travel)
FrameInput { .., pub panel: Option<Panel> }   pub enum Panel { Map, Sheet }  // only while the game runs   W: ts_input   R: ts_ui
MainAction::Talk(PersonId)                                              // W: ts_player   done by ts_story   R: ts_hud
#[derive(Message)] pub struct Travel(pub Vec3);                         // W: ts_hud, ts_ui   R: ts_player
#[derive(Resource, Default)]                                            // W: ts_player   R: ts_hud, ts_ui
pub struct Journey { pub to: Option<Vec3>, pub metres: f32, pub route: Vec<Vec3>, pub is_looking: bool }

// realm.rs
Surface::Water                             // W: ts_world   R: ts_materials. Comment: on solid surfaces alpha 255 is dry, 0 is wet
#[derive(Component)] pub struct Coarse;    // on meshes of the two coarser levels   W: ts_world   R: ts_materials
#[derive(Resource, Default)] pub struct Offers { pub ultra: bool }      // W: ts_render at the start   R: ts_ui
Vine { .., pub rungs: Option<Rungs>, pub beam: Option<[Vec3; 2]> }      // with_rungs, with_beam   W: ts_world   R: ts_animation, ts_camera
pub struct Rungs { pub aside: Vec3, pub step: f32, pub half: f32 }      // rung i hangs i * step below the anchor; Copy, PartialEq, because Vine is
impl Landmark { pub fn is_zone(&self) -> bool }                         // radius above 60 m   R: ts_ui, ts_hud

// session.rs
Saving::Failed(Cause)   pub enum Cause { Server, Full, Other }          // W: ts_net   R: ts_hud, ts_ui, hooks
#[derive(Resource, Default)] pub struct Listening(pub Option<Control>); // W: ts_ui   R: ts_input
#[derive(Message)] pub struct KeyHeard { pub code: String, pub label: String }  // W: ts_input   R: ts_ui
#[derive(Resource, Default)] pub struct Resume(pub bool);               // W: ts_app   R: ts_ui

// show.rs
Sound::Voice(EnemyKind)                    // instead of SpiderHiss, DroneSaw, TrollRoar   W: ts_enemies   R: ts_audio
Sound::{Speech(PersonId), Sip, ErrandNew, ErrandDone, Bell}             // W: ts_story   R: ts_audio
Effect::Splash                             // toward is the speed   W: ts_player, ts_enemies   R: ts_combat
#[derive(Message)] pub struct Shine { pub at: Vec3, pub color: Vec3, pub radius: f32 }  // light for one frame   W: ts_combat, ts_story   R: ts_materials

// story.rs, new
#[derive(Component)] #[require(Transform, Visibility)]                  // W: ts_story   R: ts_animation, ts_player, ts_hud, ts_ui, ts_materials
pub struct Person { pub id: PersonId, pub does: Does }   pub enum Does { Stands, Talks, Dances }  // default Stands
#[derive(Resource, Default)] pub struct Talk(pub Option<Speech>);       // W: ts_story   R: ts_ui
pub struct Speech { pub who: PersonId, pub text: &'static str, pub answers: Vec<&'static str> }   // keys of texts
#[derive(Message)] pub struct Answer(pub u8);                           // 255 is Esc   W: ts_ui   R: ts_story
#[derive(Message)] pub struct Follow(pub &'static str);                 // W: ts_ui   R: ts_story
#[derive(Resource, Default)] pub struct GoalAt(pub Option<Vec3>);       // the golden marker   W: ts_hud   R: ts_ui, ts_player
```

`ContractsPlugin` registers all resources and messages. Comments only: `ts_enemies` also raises `exposed`, `guarded` and `healing` of enemies, and also writes `Keep` when a
boss has fallen. `Errand`, `Answer`, `Talk`, `Follow` and `Shine` exist already as inner names of `net`, `enemies`, `camera` and `ui`; these import by name, so nothing breaks.
Other wishes for the contracts in `docs/BACKLOG.md` (`Struck { kind, by }`, speed of a landing, the weapon in `Strike`, what hides an enemy in `pick`) wait: no item of M2 to M6 needs them.

| What else the Ground needs, so that everything compiles, loads and plays as before | |
|---|---|
| `crates/save` | One step `full_game` from version 2 to 3: `map: 1`, `bosses_defeated: 0`, `follows: null`; whoever has played (`place` is there or `seconds_played` ≥ 1) gets a finished `passi` and `sap: 3`, others an empty list and 0. Volumes limited in `sound_settings`. `TooNew` becomes 4 and 3. Sample `v3` as the very last thing |
| `crates/net`, `config` | `on_top` names every field of `Settings` (`keys` one by one, like `learnt`); `lib.rs` line 150 compares with `Saving::Failed`; example file and its test |
| Arms for new values | `hud` (`Talk`, `Failed`), `materials` (`Water` like `Mud`), `combat` (`Splash`: nothing yet), `audio` with `examples/sounds.rs` (sounds of the elder, new ones silent), `quality` and `ui/options.rs` (`Ultra`), `rules::worth`, `ts_ai::species`, `enemies/kinds/mod.rs`, `enemies/looks.rs` |
| `crates/collision` and W1 | `capsules_in(low, high)`, `with_water(level)`, `water(x, z)` as in `world.md` §10; the first replaces the loops in `ai/field.rs` (`measure`), `camera/rig.rs` (`slide`), `player/motion.rs` (`begin_climb`) |
| `crates/rules` | `boon`, `life_of`, `energy_of`, `flask`, `gifts` as in `adventure.md` §11, with the callers named there (checked) |
| `routes`, `flora`, `world` | `Ladder::STEP` 0.42, `HALF` 0.21, `beam()`; `Vine.rungs` and `beam` filled in |
| The rest of `adventure.md` §11 | skeleton of `crates/quests`, root `Cargo.toml`, `PURE` in `xtask/src/deps.rs`, `Near.talk`, `people` in the hooks, two symbols and three keys in `ui/src/look` |
| Texts | nine `nemico-…`, `qualita-ultra`, `invio-parla`, `persona-…`, `tasto-h`, `-m`, `-c`: only what the code asks for at once |

Done when: games and settings of version 1 and 2 load, `cargo xtask ci --quick` is green, the script plays up to the saved game and *Continua*, the title is not later than today.

## 3. The order

- A wave has up to six places. Items with a comma are built one after the other in the same place. No two places own the same crate or data file.
- Some crates build on others (`worldgen`, `routes`, `flora`, `ai`), and some examples and tests compile the source of a neighbour: `render` that of `materials`, `player` that of `camera`,
  `combat` and `powers` each other's. So save only what compiles: add first, remove last.
- Then one review per item by somebody else, repairs, and the integrator joins: quick gates, route test, the playing script in Chrome with save, reload and *Continua*, commit.
  Only then the next wave starts, so after every wave the game starts, plays and saves. Whoever is not finished hands in what works.
- The integrator also repairs examples in other crates (**[code]** `crates/render/examples/light.rs` uses `Forest` and `GrabVine`, which W4 and F4 change). He writes 700 m down as ADR-002.
- Whoever works on a crate takes its lines of `docs/BACKLOG.md` along if they fit into his time, and deletes them there.

| Wave (milestones) | Min | Places | What the owner notices |
|---|---|---|---|
| 0 (all) | 150 | **Ground** · W2 ¹ · F1 ¹ · K1 ¹ · H1 · K10 ² | Folds in the clothes; the packages as one file to pass on |
| 1 (M2, M4, M5) | 110 | W4 · R1, R2 · M1, M2 · E18 · A1, E3 · A5, K3 | Real dark, warm light, glow; more forest in swings; leaves on the ground; powers grow at level 5 and 10 |
| 2 (M5, M2) | 120 | A9 · A6, A7 · A4, W6 · F2, A8 · W3, W5 · E2, E4 | **People in the village**: talking, first steps, quests, Linfa, map, sheet; round crowns |
| 3 (M2, M4, M5) | 120 | W7 · E9 · E17, E5 · M4, M3 · A2, E15 · A3, H2 | **The large world with five zones**; Giaguaro d'Ombra; heroes in spots of light, wind; music by place; Mirta's own face |
| 4 (M3, M2, M4) | 105 | K2 · F3, F4 · E7 · E16 · E14, A10 · K6 | **One click, and he travels there**; Troll delle Radici and di Pietra; litter, bark, vines; hands on the rungs; the bell |
| 5 (M4, M2, M6) | 110 | M5 · E6, E10 · K4 · K7, K8 · K9 · A11 | **Water, three lords to fight**; Sentinella Trivella; own keys, calm view, volumes; nothing gets lost |
| 6 (M2, M4, M5) | 135 | W8, W9 · E12, E13 · K5, A12 · L1, M6 · two places for what benches and judges found | Things worth finding; bodies of Colosso and Re; Mirta's quest to the lords. **The complete game** |
| 7 (M4, M6) | 135 | E11, E8 · R3, K12 · W10 · the rest for repairs | Mapinguari's own body, plant and turret; T2 and T3 in the desktop program; guide and films |
| 8 (M6) | 150 | G1, K11 | WebGPU in the browser, https |

¹ after the first commit of the Ground. ² 30 minutes instead of 50: the cure for the C library is in since `7f09099`; left are the archives,
a start with an empty HOME, `ldd` of Debian 13 and the lists for real computers. Evidence and judges: short after wave 3 (speed, pictures), full after waves 6 and 8.
M3 closes with wave 5, M2 and M5 with wave 6, M4 with wave 7, M6 with wave 8. As `picture.md` says, T2, T3 and WebGPU move from M2 to M6.

**Order inside a crate:** `flora` F1, W4, F2, W7, F3, F4, M5, W8, W9, W10 · `worldgen` W2, W4, W7, W8, W9 · `routes` W3, W7, W10 · `world` W5, W7, M5 · `materials` M1, M2, M4, M3, M5, L1, M6 ·
`render`, `quality` R1, R2, R3 · `ai` E18, E2, E9, E16 · `enemies` see §1 (13) · `rules` E18, E16 · `combat` E18, L1 · `arsenal`, `powers` E3 · `quests`, `i18n` A1, A12 · `story` A9, A10 ·
`ui` A6, A7, E14, K4 · `hud` A8, E14, K5 · `player` A5, W6, K2 · `traversal` W6, K2 · `input` A5, K3 · `animation` A4, H2, K6, K7 · `camera` E14, K8 · `audio` A2, E15, K8 · `nav` K1 ·
`net`, `save`, `app`, `web`, server K9, then G1 and K11 · `xtask` K10, G1, K11 · `bins/thespade` W7, K2, A11, R3, K12 · `e2e/play`, `GUIDA.md` A11, K12 · tools for the heroes H1, A3, H2.

**Times that looked wrong** (design → here): Ground 230 → 150, because the same files are opened once · W7 60 → 120: a new seed, 22 places, every vine · W2, W4, M5, M6, R3, G1, E7, E16, K2, K4 60 → 90: each
has two hard parts (E7: two bodies and the division of 1 114 lines; E16: twelve kinds, eight weapons; G1: builds of 8 to 10 minutes) · E18, E9, A9, K1, K6 60 → 75, E8 55 → 75 · W6 40 → 45, E10 55 → 60.
The designs count building only. The base game shows the rest: eleven parts of up to two hours, six at a time, took 6 h 37 min with review and repair. So 75 minutes per wave come on top:
19 h of building and 11 h of review and joining, about 30 hours without a pause. That leaves more than a day of reserve before each of the two dates.

## 4. If time runs short

This goes first, in this order:

1. K11, then G1: without them other devices play the WebGL2 picture as today.
2. W10, the bridges.
3. E8: Pianta Carnivora and Torretta Laser are planned, not required.
4. R3 and M6: strong computers keep the picture of T1. The report has to say that T2 was not judged.
5. K7 and H2.
6. W9, then W8. The zones keep the looks that W2 gives them.
7. Troll di Pietra in E7; own bodies of the bosses in the order E13, E11, E12 (they fight in the borrowed one in the right size).
8. A10, music by place in A2, crowns on the map, the shapes in K5.
9. M1 and L1.
10. Places 17 to 22 of the map.
11. H1, F4, F3, M3, M4, A3 (Mirta keeps the smaller body of Iara), E15 (borrowed voices), K8, K6.

Never: the Ground, W2 to W7, R1, R2, F1, F2, M2, M5, A1, A4 to A9, A11, A12, E2 to E6, E9, E10, E14, E16 to E18, Troll delle Radici, K1 to K5, K9, K10, K12, and never a review or a gate.

| When | If this is not joined | Then |
|---|---|---|
| 25 December, 18:00 | wave 3 | 1 to 4 go |
| 26 December, 12:00 | wave 5 | 1 to 6 go; wave 6 is only E12, K5, A12 |
| 27 December, 06:00 | wave 6 | What is joined becomes the complete game: gates, bench, packages, play-through until the evening. The rest follows on the 28th |
| 28 December, 18:00 | wave 8 | It is not shipped. The 29th belongs to the final audit (M7) |

## 5. What only measuring can settle

| Question | Who, when, how | If the answer is bad |
|---|---|---|
| Does the pace hold? | Integrator, after wave 1: real time against 185 minutes | More than 1.5 times: 1 to 3 of §4 go at once |
| What do R1, F1, M1 win, what do R2, M2 cost? Does M1 save its 0.3 ms? | Integrator, after wave 1, `cargo xtask bench` on a quiet laptop; before that the builder of M1, `light -- cost` | `swing` or `fight` below reach 0.77 or 55 pictures: glow off, anisotropy back to 2. M1 is not kept |
| Title with 700 m, full and empty cache | Integrator, after wave 2 (W5 is in, W7 not begun), Chrome, test map of 700 m | Above 7.6 s: the steps of `world.md` §11 |
| Which seed keeps all rules with zones, arenas and water? | W7, example `seeds`, 50 seeds | Move the place that is named by 5 to 10 m; after two hours places 17 to 22 go |
| Speed, rules per step with six pursuers, memory of the tab, people in the village | Integrator, after wave 3, bench on the new map | `flora.ron`: fewer shrubs; people without shadow, then hidden beyond 30 m |
| Is a chain of vines fast enough? 3.4 to 4.4 m/s today, running 6 | K2, wave 4, on the new map | Shorter waits in `hero.ron`; below 4.4 m/s the crowns pay only over water, and the report says so |
| Are the twelve kinds fair, three bosses among them? | E16, wave 4; integrator runs the same test again after wave 6 | `enemies.md` §11: weight x 0.5, boss life x 0.8, rank III as II |
| What does water cost? | Integrator, after wave 5, bench | Fewer things in water, half of the litter |
| Packed size of the program (17.0 of 18 MB) | Integrator, after every wave | Above 17.9: nothing new before something has left; a higher limit only by ADR |
| Do WebGPU's limits apply with `WGPU_SETTINGS_PRIO=webgpu`? | M6, in its first minutes | T2 is proven on Vulkan only, and G1 goes |
| Does the package start elsewhere? | K10: `ldd` of Debian 13, empty HOME (`cargo xtask dist` already refuses more than glibc 2.35). Windows, macOS, Safari: the owner, five minutes each, list in `README.md` | Whatever does not start plays in the browser |
| Does Chromium keep files that came with an untrusted certificate? | K11, before it builds | K11 is dropped |

Not checked here: the numbers of the prototypes in `world.md`, `picture.md` and `movement-and-shipping.md`. They were measured on a busy laptop, and this page takes them over.
