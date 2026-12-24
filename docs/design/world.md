# The large world (M2 without the picture)

Design of 24 December 2026, for builders who have not seen the code. No code of the game was changed for it.
*Measured*: today, native, time on the processor, with throw-away programs on a busy laptop (mostly the least of three to five runs; indicative).
*Tried*: the map of §3 was laid out by the crates of today. Everything called *estimate* must be measured by the item that needs it.
Fits to `adventure.md`, `enemies.md`, `picture.md` and `movement-and-shipping.md`; their items are named A, E, C/R/M/F, K. Mine are W.

## 1. What is decided

| # | Decision | Reason |
|---|---|---|
| D1 | **700 m x 700 m**, not 1 km (451 000 m² to walk on, 7 times today) | With 22 places the next one is 90 to 160 m away, so something new comes every 15 to 27 s of running. 1 km needs 45 places for the same density |
| D2 | **Everything is planned at the start**, as today: ground, ways, trees, solids. Not in pieces, not baked | With lists of what is near it costs 0.61 s instead of 0.24 s native (§2). Camera, player, materials and enemies read the `Realm` once; a world that grows would have to be rebuilt in all of them, and `movement-and-shipping.md` counts on the whole world. Baked it would be 19 MB for the leaves alone |
| D3 | **Leaves are planned when a cell is drawn for the first time** | They are almost half of the time and a third of the memory of the plan |
| D4 | Meshes are kept 150 m around the camera (`stream.keep`, today 450 = everything) | The view ends at 117 m. The title waits for about 86 blocks instead of 121 |
| D5 | Five **zones** with the five old names; places inside them get new names | Sounds, `places_found` of old games and enemies go on working by name |
| D6 | Water is at most 0.9 m deep, one wades | No swimming, nothing becomes unreachable, enemies and ways need no new rule |
| D7 | The title flight stays in the village | Only the surroundings of the start are ready then; a cut to another zone costs 1 to 2 s of darkness |
| D8 | The old map stays in the game until W7 switches to the new one in one step | The game starts, plays and saves after every item |

The integrator writes D1 down as ADR-002 (the plan calls 1 km *(initial)*), with the table of §2.

**How long is it?** On foot 6 m/s, by vine 5 s for 15 to 17 m (*measured* by the play-through: 20 s for four vines).

| Way (*tried*) | On foot | By vine |
|---|---|---|
| Today, one edge to the other | 256 m, 43 s | 15 vines, 75 s |
| New, corner to corner (18 to 20) | 617 m, 103 s | 41 vines, 205 s |
| Village, Fangaia, Cantiere, Tana, Ceiba (the whole story) | 1 310 m, 3 min 38 s | 84 vines, 7 min |
| Village to Ceiba directly | 226 m, 38 s | 13 vines, 65 s |

The story of today needs about 400 m, so it becomes three times as long, without fights and without the places beside the way.

## 2. What was measured

Milliseconds of the processor. "Lists" = the same code, but every sample asks only for what is near its block of 28 m. "Far branches" = in addition no look at the ways
for branches that are farther from all of them than they are long. Both give the same number of trees and capsules as today's code. "Leaves later" = in addition D3.

| Side, places | Code | Ground | Ways | All of `Forest::grow` | `solids()` | `ts_nav::Ways` | Memory with everything |
|---|---|---|---|---|---|---|---|
| 280, 5 | today | 72 | 1 | 214 | 21 | 6 | 17 MB |
| 700, 22 | today | 1 438 | 144 | **2 739** | 118 | 25 | 78 MB |
| 700, 22 | lists | 101 | 10 | 1 136 | 120 | 25 | 73 MB |
| 700, 22 | lists, far branches | 110 | 11 | 843 | 128 | 28 | 73 MB |
| 700, 22 | **all three: leaves later** | 108 | 12 | **460** | 124 | 25 | **46 MB** |
| 1000, 22 | today | 2 879 | 288 | 4 999 | 243 | 45 | 151 MB |
| 1000, 22 | all three | 209 | 27 | 723 | 246 | 47 | 91 MB |

- Of the 73 MB at 700 m the solids are about 19 and the grid for ways 11. About 4 200 trees, 690 000 shoots, 92 000 capsules.
- One block (28 m) of meshes: far 2.1 ms and 0.27 MB, middle 6 ms and 1 MB, near 8 ms and 1.5 MB, the same as today. New: 0.6 ms once per block for its leaves.
- A way to a far goal: 2 to 3 ms, 6.5 ms at worst, on a map of any size.
- Memory of the tab: about 30 MB more for the plan. Meshes of the forest keep their limit (`stream.most: 230` MB), those of the vines stay near 3 MB with W5.
- **The title:** the browser takes 2 to 3 times as long. Planning goes from about 0.6 s to 1.5 s; the leaves of 86 blocks cost 0.1 s, 35 far blocks less win about as much. Full cache
  6.1 s (*measured* in Chrome) -> about 7.0 s (limit 8), empty cache 13.7 s -> about 14.6 s (limit 20) (*estimate*). **This part may use 1.0 s of the 1.9 s that are left. Nobody else gets more than 0.5 s.**
- Without the lists nothing works: planning 700 m would take 7 s in the browser. **W2 to W4 are not polish, they are the condition.**

## 3. The map

x to the right (east), z down (south), one sign = 10 m x 25 m. `*` altar, `S` seed, `B` lord of a zone, `H` heart, `~` water, `^` ridge.

```text
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
^^                                                                   ^^
^^                                                                   ^^
^^                       14B*               15                       ^^
^^                                                                   ^^
^^                                13S*                  21*          ^^
^^         18*                                                       ^^
^^           ~~~                                                     ^^
^^             ~~~                                                   ^^
^^               ~~~                12*                              ^^
^^                 ~~~                                               ^^
^^                   ~~                                              ^^
^^    6B*             ~~~                 17                  10B*   ^^
^^                     19*                                           ^^
^^      ~~~~~~~~~~   ~~~         16H*                                ^^
^^    ~~~~~~~~~~~~~~~~                                  9S*          ^^
^^   ~~~~~~~5S*~~~~~~                                                ^^
^^  ~~~~~~~~~~~~~~~~~4*                        8*                    ^^
^^   ~~~~~~~~~~~~~~~~                                                ^^
^^    ~~~~~7~~~~~~~~                                       11        ^^
^^        ~~~~~~                                                     ^^
^^                                                                   ^^
^^                                                                   ^^
^^           22*                  1*                    20*          ^^
^^                                                                   ^^
^^                        2                 3                        ^^
^^                                                                   ^^
^^                                                                   ^^
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
```

| Zone (name, look) | Middle, radius | Character | What one does differently there |
|---|---|---|---|
| Il Villaggio `luogo-villaggio` | (0, 235), 105 | Open and warm, huts in the trees, ponds | No ambush: learning, talking, resting |
| La Fangaia `luogo-fangaia` | (-225, 30), 120 | Flooded forest: trunks stand in brown water, islands, mist | Wading is slow (65 %), trolls are not: **here the crowns are the better way** |
| Il Cantiere `luogo-cantiere` | (225, 30), 120 | Felled, wide and hard: stumps, iron, few trees | No cover: shots come from far away |
| La Tana `luogo-tana` | (0, -225), 120 | Darkest and densest, webs, cocoons, roots | Webs to go around, the narrowest ways |
| La Ceiba `luogo-ceiba` | (0, 0), 105 | The giant tree, quiet, visible from the platforms around it | Goal of the story, meeting point of all ways |
| (between them: "selva") | | The forest of today | Stream, lonely places in the corners |

| No. | Place | Key `luogo-` | At | Radius, role | What is there |
|---|---|---|---|---|---|
| 1 | (the village) | – | (0, 232) | 20 Start, altar | Huts, ladder, platform straight ahead, as today |
| 2 | Lo Stagno delle Ninfee | ninfee | (-86, 278) | 18 | Pond, two huts on stilts |
| 3 | Il Cerchio dei Funghi | funghi | (92, 276) | 18 | Ring of glowing mushrooms |
| 4 | Le Palafitte dei Giunchi | giunchi | (-132, 72) | 18, altar | Gate to the Fangaia: huts on stilts at the shore |
| 5 | L'Isola Sommersa | isola | (-222, 40) | 25 **Seed 0** ground, altar | Island in the flood |
| 6 | Il Trono di Fango | trono | (-284, -44) | 24 **Arena: Re della Fangaia**, altar | Dry circle behind the water |
| 7 | Il Bosco Sommerso | sommerso | (-236, 128) | 20 | Deepest water, giants on roots like stilts |
| 8 | La Porta di Ferro | porta | (132, 78) | 20, altar | Gate to the Cantiere: pipes and gears as a gateway |
| 9 | La Gru Spezzata | gru | (222, 30) | 25 **Seed 1** platform, altar | Broken crane, one gets up by ladder or vine only |
| 10 | Il Piazzale dei Ceppi | piazzale | (286, -46) | 24 **Arena: Colosso Disboscatore**, altar | Ring of stumps |
| 11 | Il Deposito dei Tronchi | deposito | (246, 122) | 20 | Piles of logs to climb on |
| 12 | L'Arco delle Radici | arco | (18, -130) | 18, altar | Gate to the Tana: one walks through a root |
| 13 | Il Nido | nido | (14, -224) | 25 **Seed 2** ground, altar | Nest of webs and cocoons |
| 14 | La Radura delle Ossa | radura | (-76, -286) | 24 **Arena: Mapinguari**, altar | Ribs of a giant beast |
| 15 | La Galleria dei Bozzoli | bozzoli | (104, -270) | 20 | Webs between trunks |
| 16 | (the Ceiba) | – | (0, 0) | 26 Heart, altar | As today |
| 17 | Il Cerchio delle Pietre | pietre | (84, -58) | 18 | Standing stones |
| 18 | La Sorgente Nascosta | sorgente | (-226, -196) | 20, altar | The stream begins here |
| 19 | Il Guado | guado | (-108, -34) | 16, altar | Stones across the stream |
| 20 | Il Gigante Caduto | gigante | (216, 226) | 18, altar | A fallen giant, hollow: one walks through |
| 21 | La Conca delle Lucciole | lucciole | (224, -218) | 20, altar | Fireflies, mushrooms, quiet |
| 22 | La Torre di Guardia | torre | (-212, 232) | 18, altar | Lookout with a hut, view of the flood |

- **It holds** (*tried* with today's crates): 304 platforms, 321 vines, 99 ladders, all places joined, everything walked to on foot. **Seed 20061232** keeps all rules (trunks 11.1 m apart,
  1.24 m free beside every vine, half gaps 4.46 to 6.14 m); with 15 other seeds two trunks stood too close. Zones, arenas and water are not in this trial, so W7 looks for the seed again.
- **Ways:** `Routes::plan` joins neighbouring places by chains of platforms and vines, and `Routes::trail` paints a path on the ground below each chain, so every way exists twice. Vines between
  neighbours (*tried*): 1-2 6, 1-3 6, 1-16 13, 2-22 8, 22-7 6, 7-5 5, 7-4 7, 4-5 6, 4-19 6, 4-16 9, 5-6 6, 6-18 10, 18-14 10, 14-13 7, 13-15 6, 13-12 6, 12-16 8, 12-17 6, 16-17 6, 16-19 7,
  16-8 9, 8-9 6, 8-11 7, 9-11 6, 9-10 6, 10-21 11, 21-15 8, 11-20 6, 20-3 8. Whoever follows the stream upwards from the flood finds the ford (19) and the hidden spring (18).
- **Altars:** 16. From anywhere the nearest is 71 m away on average, 170 m in the last corner. Every seed, gate and arena has one.
- **Places:** half of the ground lies within 60 m of one; from anywhere 61 m on average.
- Arenas lie 99 to 109 m from the seed of their zone, so its guards (they go home at 80 m) stay out of the fight.
- The names of 1 and 16 are those of their zones, so nobody reads two names at once. The middle of the zone Ceiba has to be the axis of the trunk, because
  `combat/src/effects/awakening.rs` takes the landmark nearest to `Places.heart`.

## 4. Data and types

**`assets/data/world.ron`** (types in `crates/worldgen/src/data.rs`; new fields have `#[serde(default)]`, so the old map stays valid until W7)

| New | Fields | Meaning |
|---|---|---|
| `zones: [Zone]` | `name, at, radius, look` | Look of a large area, blended over 30 m at its border. The look of a place lies on top. Zones do not overlap |
| `streams: [Course]` | `points, width: 2.8, depth: 0.55` | Water that runs through the points and falls steadily into the flood |
| `floods: [Flood]` | `at, radius, deepest: 0.85, islands: 0.3` | Standing water; share of it that is island |
| `Role::Altar` (as built, instead of `Place.altar: bool`) | | An altar in any place, today only at Start, Seed and Heart |
| `Role::Arena` | | Flat circle of 18 m without trees, pools and things; five pillars on a ring of 10 m; platform and ladder 28 m from the middle, altar 40 m, both on the side of the map's middle; no platform and no vine within 22 m (`enemies.md`, §13) |
| `pieces: {place: [Piece]}` (as built, a map by the name of the place in the world data) | `kind, at, turn, size` | Things put down by hand, relative to the place. They come after the trees that carry platforms and before all random ones, which keep away from them |
| `Place.name: ""` | | Allowed: the place has no landmark of its own |

`looks` and `habits` move from `world.ron` to **new** `assets/data/flora.ron` (W2, `WorldData::read` joins the two), so that the picture and the map never edit the same file.

**`crates/worldgen/src/land.rs`**: lists per block of 28 m, made in `Land::new`: `near_flats`, `near_pools`, `near_places`, `near_waters` (index lists; a thing counts as near when its reach
plus 21 m touches the middle of the block). `new`, `shares`, `blend`, `look`, `room`, `shore` ask only these. That is how the trial of §2 did it, in about 40 lines.
New: `Land::water(at: Vec2) -> Option<Water>`, `Water { level: f32, depth: f32, shore: f32, flow: Vec2 }`.

**`crates/routes/src/plan.rs`**: `cost()` gets the platforms and vines near the chain that is being planned instead of all, and stops as soon as it is worse than the best try. Keeps 22 m away from arenas.

**`crates/flora`**: `Tree` asks `Routes::room` once per branch and once per tree: farther away from all ways than it can reach, it needs no look at each point and shoot.
`Forest::grow` makes trunks and branches; **new** `Forest::leaf_out(cell)` makes the shoots with a stream of its own (`Rng` from seed and cell), so the order of drawing does not matter.
**New** `Kind::Pillar` (broken trunk, 0.7 m thick, 5.5 m high, solid), later six more in W8 and W9.

**`crates/world`**: `realm()` makes a `Landmark` from every zone first, then from every place with a name. The radius of an arena's landmark is 18 m, because `BossFight` begins there.
`Places.altars` in the order of `world.ron`; `Places.seeds` as today.

## 5. Water

- **Where:** flood around (-225, 70), radius 85 m; stream of 287 m through (-226, -196), (-196, -150), (-150, -100), (-108, -34), (-138, 14), (-160, 34).
- **Ground:** inside a flood the ground is `level - clamp(0.35 + 0.75 x noise, -0.4, 0.85)` with a noise from -1 to 1 and 18 m wide: water up to 0.85 m deep, and
  on about a fifth of the area (*estimate*, one number in the data) islands up to 0.4 m high. The level is the average height that the ground had there; over the last 12 m it goes over into the land.
  A stream cuts 0.55 m into its bed; its banks are lifted where the ground is lower than the level. Altars, seeds and the start lie 0.3 m above the water; ladders may end in it.
- **What is seen:** `picture.md` M5 (`Layer::Water`, `crates/flora/src/water.rs`) reads `Land::water` for colours, shore and current. Until M5 is there, W4 draws the surface with the layer
  `Mud`, one grid of 1 m per cell: brown water, no new shader, no new kind of draw call. M5 then changes the layer and the data of the vertices, not the shape.
- **What is felt:** `Solids::water(x, z)` gives the level. The hero wades from 0.35 m on: 65 % of his speed (`hero.ron`: `wade: (deep: 0.35, speed: 0.65)`). Dodging stays as it is, the fights count on it. Machines and beasts are slowed the
  same way if E9 wants it (one line), trolls never. Splash and sound: `Effect::Splash` (C1), step sound by `Solids::water` in `ts_audio`.

## 6. What looks at everything today, and what has to change

| What | Where | Cost, 280 -> 700 m (*measured*, native) | Change |
|---|---|---|---|
| All capsules for each new piece of the enemies' map, up to 9 pieces in one step | `ai/src/field.rs`, `measure()` | 0.11 -> **0.60 ms each**; in the browser up to 13 ms in one step (*estimate*) | W1: `Solids::capsules_in`, 0.08 ms for any size |
| All capsules while a trunk hides the hero | `camera/src/rig.rs`, `slide()` | every frame | W1 |
| All capsules when a climb begins | `player/src/motion.rs`, `begin_climb()` | 0.11 -> 0.63 ms once per climb | W1 |
| All blocks in every frame | `world/src/stream.rs`: `show`, `count_missing`, `next_job`, `measure_shades` | 121 -> 676 blocks | W5: only the window of blocks within 164 m (at most 169) |
| All vines get a mesh at the start | `world/src/ropes.rs`, `spawn()` | 3 -> **33 MB** | W5: made within 95 m, at most two per frame, given back beyond 120 m |
| All flats, pools and places for every sample | `worldgen/src/land.rs` | 0.07 -> 1.4 s | W2 |
| All capsules while loading: `camera/src/scenes.rs`, `nav/src/ground.rs`, `materials/src/beams.rs` | | once, some ms | stays |
| All floors (27 -> 304): pointer, platforms, camera, aim, hints | `player`, `camera`, `combat`, `hud` | 0.14 -> 0.2 µs per look | stays |
| All vines (39 -> 420): sway, offer, compass, hints | `contracts/src/realm.rs`, `player`, `hud` | some µs per step | stays |
| All altars and landmarks | `story`, `ai`, `audio`, `hud` | nothing | stays |

Already independent of the size: a step of the hero 3.4 µs, a ray of the camera 0.8 to 1.0 µs, `gather`, `ts_nav::Ways` (window of 80 m).

## 7. Saved games, compass

- `Progress.map` says for which map `place` and `altar` were written; `ts_core::MAP` is the map of this program (1 today, 2 from W7 on). Games of version 2 get `map: 1` in the step to version 3
  that adventure and enemies share. A game with another number wakes at the altar of the zone it found last (`places_found`), else in the village, with full life; `place` and `altar`
  are written anew, `map` is set. Level, seeds, places, bosses, quests and ending stay. This also serves every later change of the map.
- A test in `crates/worldgen` keeps a fingerprint of `seed`, `side` and `places`: whoever changes the map without raising `MAP` gets told, instead of a player who wakes up inside a tree.
- The compass leads to Seed 0 first, then to the nearest missing one, then to the Ceiba (`hud/src/compass.rs`). That stays; a zone says its name when one enters it.

## 8. Tests that prove that everything can be reached

| Test | Where | Proves |
|---|---|---|
| `the_forest_of_the_game_keeps_its_rules` (exists: flood fill of 0.5 m, then walking with the hero's body) | `flora/tests/forest.rs` | Every altar, seed, ladder, place and arena can be reached on foot from the start, now also through water |
| `every_place_hangs_together` **new** | `routes` | Every platform can be reached from the start by vines alone; no platform and no vine within 22 m of an arena |
| Six tests of every vine and ladder (exist, 28 vines) | `bins/thespade/tests/routes.rs` | With 321 vines 12 times as long. New: every vine **once in each direction** by click on Facile, split into eight threads; the other five variants take every eighth vine; every ladder once; on foot from every altar to the three nearest goals |
| `nobody_waits_long_for_an_altar` **new** | `worldgen` | Nearest altar at most 180 m away, each seed and arena within 45 m |
| `from_everywhere_the_forest_is_cheap_enough` (exists) | `world/src/stream/tests.rs` | At all 22 places and 40 other points: at most 250 draw calls and 600 000 triangles |
| `at_full_speed_there_is_never_a_hole` (exists) | same | The run of the story: village, Fangaia, Cantiere, Tana, Ceiba |
| An old game (`samples/v2`) on the new map | `player` | Wakes standing free at an altar and keeps level and seeds |
| `the_spot_of_the_finale_is_free_in_every_forest` (exists) | `flora` | 8 seeds instead of 26, because each forest is 6 times as large; the test of 1000 m stays |

## 9. Items

Every item: `clippy`, tests and `fmt` of its crates. After each one the game starts, plays and saves; up to W6 with the map of today.

| Id | Title | Owns | Min | Needs | What the player notices · the test |
|---|---|---|---|---|---|
| W0 | Ground, in one step with A0, E1, C1, K0 | `crates/core`, `crates/save`, `crates/collision` | 30 | – | Nothing · old games load with `map: 1`; `capsules_in` finds what a loop over all finds at 1 000 random places; `water` gives back what was put in |
| W1 | Neighbours instead of everything | one function each in `ai/src/field.rs`, `camera/src/rig.rs`, `player/src/motion.rs` | 30 | W0. **Lands before E2 (ai), A5 and K2 (player), E14 and K8 (camera)** | No stutter when enemies come · the existing tests of the three crates; a piece of the map costs the same in a forest of 700 m |
| W2 | Zones, water, arenas and lists | `crates/worldgen`, `world.ron`, new `flora.ron` | 60 | – | Nothing yet · the map of today gives the same heights to the bit; ground around seeds, altars and arenas is dry and flat; depth never above 0.9 m; stream never flows uphill |
| W3 | Ways for a large map | `crates/routes` | 45 | W2 | Nothing yet · `every_place_hangs_together` on a test map of 700 m; same ways as today for the old map |
| W4 | Fast planting, water, pillars, pieces | `crates/flora` | 60 | W2. Alternates with F1 to F4, see below | Title a little sooner · leaves are the same in any order of drawing and never in a way; time of 700 m printed; water never above its shore |
| W5 | Only what is near | `crates/world` | 55 | W0, W4 | Title sooner, less memory · tests of holes, jumps and costs as today with `keep: 150`; vines have meshes only within 120 m |
| W6 | Waking up on a new map, wading | `crates/player`, `hero.ron` | 40 | W0. After A5, before K2 | Slow in deep mud pools · old sample wakes free at an altar; 65 % at 0.5 m of water, 100 % at 0.2 m |
| W7 | **The new map** (integrator, or he lends the paths) | `world.ron`, `bins/thespade/tests/routes.rs`, names in `gioco.ftl`, `MAP` in core, places in the tests of `flora` and `world` | 60 | W1 to W6 | Five zones, 22 places, flood and stream · all tests of §8; one tour in Chrome with `e2e/play.mjs` |
| W8 | Things worth finding, first half | `crates/flora/src/props/`, `pieces` in `world.ron` | 60 | W7 | `Ribs` (14), `Arch` (12), `Hollow` (20), `Crane` (9) · the hero walks through arch and hollow; at most 1 500 triangles each |
| W9 | Second half, and the looks of the zones | same | 60 | W8 | `Monolith` (17), `Stilts` (2, 4, 7), numbers of trees, plants and things per zone in `flora.ron` · one picture per place, looked at; costs in every zone |
| W10 | Rope bridges, **first to go** | `crates/routes`, `crates/flora` | 60 | W7 | Six platforms joined by bridges of overlapping `Floor`s, so one can run up there · hero and enemy cross them both ways |

**Order:** W0 and W1 with the common ground, W2 beside it (F1 has `crates/flora` meanwhile). Then W3, W4 and W6. Then W5, then W7. Then W8, W9, W10. The longest line is
W2, W4, W5, W7 = about 4 hours, and 6 with W8 and W9, with two or three builders. **After W7 the large world is complete and can be shipped**; W8 to W10 make it better one by one.
`crates/flora` is wanted by picture and world, so it is handed over in this order: F1, **W4** (the fixed hour that
`picture.md` asks for is the second one), F2, F3, F4, M5, **W8**, **W9**. If somebody is late, W4 goes first: without it there is no large world.
Props are cut in W4: `props.rs` (990 lines) becomes a folder with one file per group, so that W8 and the picture do not meet.

## 10. Changes for the integrator (W0)

| Where | Change | Writes | Reads |
|---|---|---|---|
| `crates/core/src/progress.rs` | `pub const MAP: u32 = 1;` (2 with W7); `Progress.map: u32`, set to `MAP` in `Progress::new` | `ts_player::hero` after moving a hero | `ts_player::hero` when a game begins |
| `crates/save/src/schema.rs` | In the common step to version 3: `map: 1` | | |
| `crates/collision` | `Solids::capsules_in(&self, low: Vec3, high: Vec3) -> impl Iterator<Item = &Capsule>`: through the tree that exists, no allocation | | `ts_ai`, `ts_camera`, `ts_player` |
| `crates/collision` | `Solids::with_water(self, level: impl Fn(f32, f32) -> Option<f32>) -> Self`: one value per metre, like the ground (2 MB); `Solids::water(&self, x: f32, z: f32) -> Option<f32>` | `ts_flora::Forest::solids` | `ts_player`, `ts_audio`, `ts_ai`, `ts_enemies` |
| `crates/contracts` | **Nothing.** `Landmark` and `Places` stay as they are: zones are landmarks with a radius above 60 m. `Surface::Water` and `Effect::Splash` come with C1 | | |

## 11. The three largest risks, and the way out that is taken without asking

| Risk | Way out |
|---|---|
| **The title comes later than 8 s** with a full cache, because browser and other parts take more than estimated | After W5 the integrator measures it once in Chrome with a map of 700 m, before W7 begins. Above 7.6 s, in this order (gains are *estimates*): `keep` 150 -> 133 (0.1 s); the title stands when the blocks within 90 m are there, the others come behind the haze while it is shown (0.2 s); `side` 600 and all places x 6/7 (0.2 s; *tried*: 256 platforms, 273 vines, a fifth fewer trees, the seed has to be looked for again) |
| **Fangaia or Cantiere break 250 draw calls, 600 000 triangles or 55 pictures**: water, wide views and set pieces come together there | In this order, all numbers in data files: no small things in water, a third fewer shrubs in that look (`flora.ron`), pieces not drawn at the farthest level, one more thick-leaved tree row at the edge of the clearing |
| **The new map does not get through its tests**: a vine blocked, a place cut off, two trunks too close | An example `seeds` in `crates/routes` tries 50 seeds in a minute (the trial took 1 to 2 s each) and names those that keep all rules. If none does, the place that is named moves by 5 to 10 m. If W7 is not done after two hours, places 17 to 22 are left out: they carry nothing of the story |

## 12. Left out, and why

- **1 km:** twice the ground, half again the planning time and twice the memory for the same number of places. `side` and the 1000 m test stay, so it can grow later.
- **Swimming, boats, diving, waterfalls, caves, inside of houses:** each needs new movement, a new camera and new ways for enemies.
- **Making the world while playing, a baked world file, a second thread:** not needed at 0.6 s; plain http has no shared memory for threads anyway.
- **Secrets that are saved one by one:** nothing in the other designs gives them a meaning; places have names and altars instead.
- **Weather, day and night, seasons:** the baked light belongs to one sun.

## 13. What this part needs from others

- **Picture:** water by M5 from `Land::water`. The map of the light shafts (`crates/materials/src/beams.rs`, `SIDE = 256` for the whole land) becomes 2.8 m per point instead of 1.2: 512 points, or
  only the surroundings. F1 to F4 keep the number of shoots, or give W4 the new number.
- **Enemies:** a zone is large now, so *at home* = within the radius of the zone, **without** the 40 m on top. No ambush in the whole zone of the village: one more condition in `Director::is_quiet`, which knows only altars (25 m) today.
- **Adventure:** all 16 altars count for `Altars`. Lights of altars hidden beyond 120 m (`story/src/glow.rs` lights all of them today). The map writes zones (radius above 60 m) larger than places. `roam-<zone>` works by name.
- **Movement:** long ways over water cost 1.5 times as much (`Solids::water`); a chain of swings is slower than running today (3.4 m/s in the play-through, 4.4 in your count, running 6). It has to come close to 6, or nobody uses the crowns in a large world except in the water.
