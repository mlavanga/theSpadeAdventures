# Enemies, bosses and growth (M4)

Six more enemies, three bosses and superpowers that grow with the hero, on top of the base game. Numbers and names come from the code of
24 December. Paths without `crates/` or `assets/` in front are files of the crate that the line names.

**The numbers of sections 3 to 6 are those of the plan.** Building and the work on fair fights (E16, 26 December) have changed many of them. What
counts stands in `assets/data`: `enemies.ron`, `encounters.ron`, `rules.ron` and `powers.ron`; why, in ADR-001, item 21.

**What a player gets.** From level 3 on the forest sends more than spiders, drones and mud trolls: something with turquoise eyes that comes
from behind, a machine that runs into the trunk behind you, roots that burst out of the ground. Each hostile zone has an arena with its lord.
At level 5 and 10 both superpowers become larger and stronger.

**What stays as it is.** Brain, turns, director, meshes made in code, rules, the three kinds of today, and levels 1 and 2 of every game.

## 1. Decisions

| # | Decision | Reason |
|---|---|---|
| D1 | All nine kinds are registered at once in the first item. A kind without a body of its own **borrows** model and sounds of its family, scaled to its height, and is sent to the player only when `kinds::has_body(kind)` says so | Afterwards nobody waits for anybody, and after every item the game starts, plays and saves |
| D2 | New kinds come from level 3 on. Levels 1 and 2, all guards on Facile and those of the Fangaia stay as they are | The base game is balanced there (100, 93 and 54 % won), and most players begin on Facile |
| D3 | The models are **baked**: `assets/enemies/<key>.body`, written by an example of `ts_enemies`. They are read as `crates/animation/src/clips.rs` reads its clips; the code that makes them stays out of the web program | A model costs 0.3 s native, nine more about 4 s in the browser (estimate), and the title has 1.9 s left with a full cache. The program has 0.6 MB left (16.4 of 17 MB) |
| D4 | No new surface: every kind uses the painted surface of its family and gets its colours from its vertices | A surface costs 0.3 to 1.7 s of loading (measured before, native) and memory; no new shader variant either |
| D5 | A weakness is a **moment, not a matter**: after an attack that missed, the enemy is `exposed` (double damage, exists) and shows an azure star | Each hero has only two weapons, so "weak to fire" would punish the choice of the hero |
| D6 | `most: 6` stays; a boss has at most three helpers | The base game was measured with this limit: 59 pictures a second in Chrome |
| D7 | Zones are found by the name of their landmark, no longer by the seed that lies there | The world will be larger and may have more seeds or none in a zone |
| D8 | Bosses are optional and stand away from the seeds | Plan 5.10; nobody gets stuck in the story, and old games stay valid |
| D9 | Ranks come with the level, there is nothing to choose | No new page, nothing more to save |
| D10 | A boss is an enemy with phases, not a new kind of thing | Everything that fights, draws, saves and simulates enemies works for it |

## 2. Changes in the data types

**`ts_core`** (`Progress` in item E1, `EnemyKind` in E18)

| Where | What | Writes | Reads |
|---|---|---|---|
| `cast.rs`, `EnemyKind` | After the three old ones: `GiaguaroDOmbra = "giaguaro_d_ombra"`, `SentinellaTrivella = "sentinella_trivella"`, `TrollDelleRadici = "troll_delle_radici"`, `PiantaCarnivora = "pianta_carnivora"`, `TorrettaLaser = "torretta_laser"`, `TrollDiPietra = "troll_di_pietra"`, `Mapinguari = "mapinguari"`, `ColossoDisboscatore = "colosso_disboscatore"`, `ReDellaFangaia = "re_della_fangaia"` | – | all |
| same | `family()` for the new ones, new `is_boss()` | – | `ts_ai`, `ts_enemies`, `ts_combat`, `ts_rules`, `ts_hud` |
| `progress.rs`, `Progress` | `bosses_defeated: u8`, one bit per boss, with `has_beaten(EnemyKind)` and `beat(EnemyKind)` | `ts_combat`, where it counts `enemies_defeated` | `ts_enemies`, `ts_ui`, `ts_story` |

**`ts_contracts`** (E1)

| Where | What | Writes | Reads |
|---|---|---|---|
| `battle.rs` | `#[derive(Resource, Default)] pub struct BossFight(pub Option<Entity>)`: the boss that the hero fights now | `ts_enemies` | `ts_hud` (bar), `ts_audio` (music), `ts_camera` (distance) |
| `battle.rs` | `#[derive(Resource, Default)] pub struct Hunted(pub Option<f32>)`: metres to the nearest enemy that knows of the hero, from `Brain::is_alert`; not one on the ground while he is up on a platform or a vine | `ts_enemies`, in `think` | `ts_player` (ends a journey, `movement-and-shipping.md`) |
| `show.rs`, `Sound` | `Voice(EnemyKind)` instead of `SpiderHiss`, `DroneSaw`, `TrollRoar` | `ts_enemies` | `ts_audio` |
| `battle.rs`, `Conditions` | No new field. Its comment says that `ts_enemies` raises `exposed` and `guarded` of enemies, and `healing` of a boss that is left alone | `ts_enemies` | `ts_combat` |
| `session.rs`, `Keep` | Comment only: also written by `ts_enemies` when a boss has fallen | `ts_enemies` | `ts_player`, which asks for `SaveNow` |

**`ts_save`** (E1): step 2 → 3 in `schema.rs` inserts `bosses_defeated: 0`, new sample `samples/v3/save.json`. If other parts need new fields in the
same days, all of them go into this one step.

**`ts_rules`** (E18): `worth: {<key>: n}` as a map instead of three single fields; `fight.boss_stun: 0.3` and `felt_stun(kind, seconds)`, used by
`ts_combat::harm::hurt` and by the simulation. Reason: the Martello Sismico stuns for 0.7 s with every blow and would hold a boss for ever;
0.21 s only delays (`SHOCK` in `brain.rs` is 0.22).

**`ts_ai`** (`species.rs`; every new field has a default, so the three old entries of `enemies.ron` keep their text)

| Type | New | Meaning |
|---|---|---|
| `Species` | `comes: Runs \| Rises(ring: (f32, f32))` | `Rises`: 1.2 s out of the ground so many metres from the hero (`Mood::Rise`), only if he stands on the ground |
| | `stalks: bool` | Circles outside of the hero's view, veiled, and attacks from there |
| | `armour: bool` | `guarded` (damage × 0.4, no stun) as long as it is not exposed |
| | `leash: f32` | Today the constant `LEASH`, 45 m, which becomes the default |
| | `phases: Vec<Phase>` | Only bosses. `Phase { below, haste, calls: Vec<(EnemyKind, facile, medio, difficile)> }` |
| `Gait` | `Rooted` | Turns, never walks, looks for no way |
| `Attack` | `exposes: f32` | Seconds for which it stands open after this attack has **missed** |
| | `phase: u8` | The boss has it from this phase on, 0 = from the beginning |
| `Form` | `Charge { speed, lead, crash }` | Runs in a straight line that is fixed at 80 % of the warning, like `Dive` but on foot. If a trunk or rock stops it: open for `crash` seconds |
| | `Erupt { radius, lead }` | Something breaks out of the ground at the mark; whoever stands more than 2 m higher is safe |
| | `Beam { width }` | A straight ray to the mark, cut off by `Solids::cast` |
| `Scene` | `life: f32`, `gaze: Vec3` | Share of its life; where the hero looks (`Body::forward`) |
| `Plan` | `opens: f32`, `roars: Option<u8>`, `fades: bool` | Stands open from now; a phase begins; is veiled |
| `Brain` | `mark() -> Option<Vec3>` | So that the ring and the ray can be drawn |
| `Moment` | `homes: [Option<(Vec3, f32)>; 3]` instead of `seeds`; `level: u32`, `ready: u16` (one bit per kind), `wanted: Option<Family>` | What the director has to know, see §5 |

A hit of a new form leaves through `Plan.blow` like every other one, so `foes.rs` and `balance.rs` need little. From E18 on all of these
types exist, also `Mood::Rise` and `Mood::Roar(u8)`, without an effect: a new form ends at once. Eyes lie at 0.85 of the height, other senses are those of the family.

## 3. The six kinds

Medio, level 1; difficulty and level do the rest (`rules.ron`). Body: radius × height. Attacks: damage · reach in m · warning / strike / recovery / pause in s.

| | Giaguaro d'Ombra | Sentinella Trivella | Troll delle Radici |
|---|---|---|---|
| Body | life 130, 0.5 × 1.1 m, speed 8.5, circle 8, retreat 1.4, poise 10, weight 0.9 | 260, 0.65 × 2.3 m, 4.2, circle 4.5, poise 28, weight 0.3 | 270, 0.65 × 2.6 m, 3.4, circle 5, poise 28, weight 0.3 |
| Attack 1 | Leap 30 · 3.5–10 · 0.6/0.7/0.5/1.6, exposes 0.9 | Charge (11 m/s) 37 · 4.5–14 · 0.9/1.3/0.6/1.6, exposes 0.8, crash 2.4 | Erupt (radius 1.6) 18, holds the feet: stun 0.8, slow 2 · 5–22 · 1.1/0.6/0.5/1.8, exposes 1.4 |
| Attack 2 | Swipe 19 · 0–2.2 · 0.45/0.4/0.4/1.2 | Swipe (arc 0.6) 28 · 0–3.0 · 0.6/0.6/0.6/1.2 | Swipe (arc 1.6) 32 · 0–4.2 · 0.8/0.7/0.7/1.2 |
| How it comes | From behind, veiled, without a sound until the hiss of the warning | Walks up noisily; its drill is heard 20 m away | Out of the ground 6 to 10 m away; the soil trembles first |
| Weakness | Lands with its chest on the ground if you roll | The drill sticks in the trunk behind you | Its arms are in the ground while the roots are out |
| The player learns | To look around, and to roll at the star | To choose where he stands | To leave trembling ground, and then to run **towards** him |
| Shape | Clay cat, lean, head low, long tail; near black with rings that shine a little; ~24 bones, four `Foot` | Crate on two bent legs, cone drill as right arm, claw as left one, a red lamp; ~14 bones, `slab` and `lathe` | Skeleton of the mud troll, slimmer; body of braided `tube`s, moss, amber eyes; arms end in roots |
| Family surface | spider | drone | mud troll |
| XP | 30 | 40 | 40 |

| | Pianta Carnivora | Torretta Laser | Troll di Pietra |
|---|---|---|---|
| Body | life 170, 0.6 × 2.2 m, `Rooted`, weight 0 | 110, 0.5 × 1.5 m, `Rooted`, weight 0 | 300 with `armour`, 0.85 × 3.0 m, 2.8, poise 60, weight 0.1 |
| Attack 1 | Swipe (bite) 33 · 0–3.4 · 0.7/0.5/0.6/1.2, exposes 1.2 | Beam (width 0.35) 26 · 2.5–30 · 1.1/0.35/0.5/2.0, exposes 1.2 | Swipe all around 39, stun 0.5 · 0–3.6 · 1.2/0.9/1.1/1.6, exposes 2.2 |
| Attack 2 | Throw (sap) 15, slow 2.5 · 4–16 · 0.8/0.6/0.5/2.0 | – | Swipe 38 · 0–3.3 · 1.0/0.8/0.8/1.2; Throw (rock) 30 · 7–28 · 1.0/0.9/0.7/2.0 |
| How it comes | Sprouts 5 to 8 m away, never alone | Unfolds out of a buried box 12 to 20 m away, never alone | Sits there as a boulder and stands up |
| Weakness | Its head lies on the ground after a miss | Nothing within 2.5 m | Glowing cracks after the slam |
| The player learns | Distance, and which enemy to take first | To use trunks as cover, then to run up | To provoke the right attack instead of hitting more |
| Shape | Stem of three `tube`s, two toothed lobes, leaves as `slab`s; ~14 bones; red inside, visible from afar | Tripod, turning head, long barrel, red lens; ~5 bones | Mud troll's skeleton with boulders instead of muscles, light joints |
| Family surface | mud troll | drone | mud troll |
| XP | 25 | 25 | 50 |

- **Who reaches a platform.** Jaguar, drill and root troll do not. When the hero is higher above the ground than `high` (4 m), the director
  only draws kinds that fly or have a `Throw` or `Beam`; this follows from the species, nothing is written down twice. The test
  `everybody_waits_where_one_of_its_attacks_begins` then asks this only of those kinds.
- **The veil** is the alpha mask with which enemies dissolve today (`Dress::dissolving`), at 0.45: a dark, grainy shape with bright eyes. It ends with
  the warning. Its pipeline is already prepared while loading.
- **Signs.** Yellow star: dodge (exists, `gleam.rs`). Azure star: strike now, from `conditions.exposed`, so the EMP of Zeno gets it too. Ring on the
  ground for `Erupt`, thin red line for `Beam`; both stop moving when the mark is fixed. All are drawn by `ts_enemies`.
- **Movement** as today: a `Motion` per kind computes the pose from speed, mood and `Act`; blend with `ease`, two or four `Foot`s.

## 4. The three bosses

They strike as hard as a mud troll and half again as often; §9 has the first try in the simulation behind this. No boss staggers (`poise: 1000`), and
each has `leash: 24`.

| | Mapinguari | Colosso Disboscatore | Re della Fangaia |
|---|---|---|---|
| Arena | La Radura delle Ossa, `luogo-radura`, near the Tana | Il Piazzale dei Ceppi, `luogo-piazzale`, near the Cantiere | Il Trono di Fango, `luogo-trono`, near the Fangaia |
| Body | life 1 500, 1.3 × 4.6 m, speed 5.0 | 1 800, 1.5 × 5.2 m, 4.0 | 1 700, 1.4 × 4.8 m, 3.4 |
| From the start | Claws: Swipe 36 · 0–4.5 · 0.8/0.7/0.6/0.7. Leap 38 · 6–14 · 1.0/0.9/0.7/1.1, exposes 1.4. Trunk: Throw 28, splash 2 · 9–34 · 1.1/0.9/0.6/1.2 | Saw: Swipe 37 · 0–5 · 0.9/0.8/0.6/0.7. Stamp: Swipe all around 34, stun 0.5 · 0–4.2 · 1.1/0.8/0.8/1.0. Charge (12 m/s) 39 · 7–20 · 1.1/1.8/0.8/1.2, exposes 1.0, **crash 3.0** | Club: Swipe 38 · 0–5 · 0.95/0.8/0.6/0.7. Earthquake: Swipe all around 34, stun 0.5 · 0–6.5 · 1.3/0.9/0.8/1.1, exposes 2.0. Mud: Throw 27, splash 2 · 8–34 · 0.95/0.9/0.6/1.2 |
| Below 65 % | The mouth in his belly breathes: narrow Swipe 24, slow 3 · 0–9 · 1.2/1.2/0.5/1.2, exposes 2.2. Calls 1/2/3 Ragni | Beam 28 (width 0.6) · 5–36 · 1.2/0.5/0.5/1.3. Calls 1/2/3 Droni | Geysers: Erupt 22 (radius 2) · 5–26 · 1.1/0.6/0.5/1.1. No helpers yet |
| Below 30 % | Haste 1.2. Calls 0/1/1 Giaguaro | Haste 1.2 | Haste 1.2. Calls 0/1/2 Troll delle Radici |
| How it is beaten | Get him to breathe, roll aside, strike the belly | Stand before a pillar and step aside: he runs into it | Keep off the ground that trembles, run in after the earthquake |
| Shape | Our own beast after the Brazilian legend: long red-brown fur in shags, one eye, toothed mouth in the belly, claws; clay on the troll's skeleton | Tree harvester on two legs, cabin with a searchlight, circular saw left, grapple right; parts of the drone and the legs of the Trivella | Mud troll with a crown of roots and shelf fungi, a trunk as club, always dripping |
| XP | 200 | 200 | 200 |

**The fight** (new file `boss.rs` in `ts_enemies`, a state of its own beside `Wild`)

1. The hero comes within 60 m of the landmark and has not beaten this boss: it sits in the middle, turned to him, and does nothing.
2. He enters the circle (`Landmark.radius`) or strikes it: `BossFight(Some(boss))`, roar, name, banner. Ambushes and guards are quiet during the fight.
3. Below 65 % and 30 % of its life it roars for 1.6 s (`Mood::Roar`): a push without damage within 6 m, and the helpers come in at the rim, never more
   than three at once (the numbers above are for Facile/Medio/Difficile). A boss needs no turn (`Turns`), only the helpers do: on Facile one attacks at a time.
4. The hero runs away: at the end of its leash the boss walks back (`Mood::Return`, exists) and heals 10 % a second; the helpers leave. No walls, no lock.
5. The hero falls: as always `Respawn`, last altar, the boss is whole again.
6. The boss falls: the helpers dissolve, it lies for 4 s, then dissolves; experience, banner, `Keep`, the zone rests for two calm periods.

**Saved** is only `bosses_defeated`. Whoever leaves in the middle of a fight begins it anew; if he comes back inside the circle, the boss waits until he
moves or strikes. A boss that is still alive can also be fought after the ending. It is not needed for the ending.

**The arena** is a landmark of `world.ron` with one of the three names. Is it missing, there is no boss, and nothing else changes.

## 5. When and where they come

`encounters.ron` (read by `director.rs`): `homes: {mostro: "luogo-tana", robot: "luogo-cantiere", troll: "luogo-fangaia"}`; at home = within the landmark's radius
+ 40 m. `Moment.seeds` becomes `Moment.homes`. Each entry gets `from_level` and `alone`. A kind with `from_level` above 1 that has
not come since the game was started counts three times, a family that the followed quest asks for twice (`Moment.wanted`, from `ts_quests` once it exists).

| Kind | Weight anywhere | Factor at home | At most | From level |
|---|---|---|---|---|
| Ragno, Drone, Troll di Fango | 3.0, 2.2, 1.2 as today | 5, 6, 8 as today | 5, 3, 2 | 1 |
| Giaguaro d'Ombra | 1.5 | 3 | 2 | 3 |
| Sentinella Trivella | 1.0 | 3 | 2 | 3 |
| Troll delle Radici | 0.8 | 3 | 1 | 4 |
| Pianta Carnivora | 0.6 | 3 | 1, `alone: false` | 3 |
| Torretta Laser | 0.3 | 5 | 2, `alone: false` | 4 |
| Troll di Pietra | 0.4 | 3 | 1 | 6 |

Guards of the seeds: Facile and the Fangaia, where the hero comes at level 1 or 2, stay as they are. On Medio and Difficile one guard of the second and one of
the third seed are replaced: a Trivella at the foot of the platform, a Giaguaro with the spiders. Kinds that are not ready are passed over (`Moment.ready`).

## 6. Ranks of the superpowers

Rank I from level 1, II from level 5 (350 XP: about two seeds with their guards), III from level 10 (1 350 XP: the story and the bosses).
`powers.ron`: each power becomes a list `[(from: 1, power: (…)), (from: 5, …), (from: 10, …)]` of whole entries. `ts_arsenal::power_at(id, level) -> &'static Power`;
`power(id)` stays rank I.
`cast.rs` in `ts_powers` takes the level from `Game`; `Running` keeps the `&'static Power` with which it was cast. Speeds, times and energy never
change, so the pictures in `ts_combat` need nothing.

| Superpower | I | II | III |
|---|---|---|---|
| Pioggia di Spine | damage 6 a wave, radius 6, slows 4 s, recharge 12 | 7, 6, 5, 11 | 8, 7, 6, 10 |
| Balzo del Giaguaro | 12 m, recharge 8 | 14, 7 | 16, 6 |
| Scossa Tellurica | radius 7, damage 34, stun 1.5 | 8, 40, 1.8 | 9, 46, 2.1 |
| Corteccia di Ferro | draws within 10 m, recharge 20 | 12, 18 | 14, 16 |
| Marea Curativa | 35 % of the life, recharge 18 | 42 %, 17 | 50 %, 16 |
| Spirito dell'Anaconda | 15 × 1.5 m, damage 42 | 17 × 1.7, 49 | 19 × 1.9, 56 |
| Impulso EMP | radius 8, damage 22, robots open 3 s | 9, 26, 4 | 10, 30, 5 |
| Sciame di Lucciole | 2 groups | 3 | 4 (`HELPERS` in `spells.rs` is 4) |

`ts_powers` writes the banner when the rank rises. The page Superpoteri shows the numbers of the present rank and what the next one brings and when;
the two symbols on the display carry one, two or three dots.

## 7. Texts (E18 puts all of them in; `gioco.ftl`, `hud.ftl`)

| Key | Text |
|---|---|
| `nemico-<key>` | Giaguaro d'Ombra · Sentinella Trivella · Troll delle Radici · Pianta Carnivora · Torretta Laser · Troll di Pietra · Mapinguari · Colosso Disboscatore · Re della Fangaia |
| `luogo-radura`, `-piazzale`, `-trono` | La Radura delle Ossa · Il Piazzale dei Ceppi · Il Trono di Fango |
| `capo-mapinguari-inizio`, `-fine` | Il Mapinguari si è svegliato! · Il Mapinguari è caduto. La Tana respira di nuovo. |
| `capo-colosso_disboscatore-inizio`, `-fine` | Il Colosso Disboscatore si mette in moto! · Il Colosso tace. Il Cantiere è fermo. |
| `capo-re_della_fangaia-inizio`, `-fine` | Il Re della Fangaia esige il suo tributo! · Il Re è tornato fango. La Fangaia è libera. |
| `avviso-grado-due`, `-tre` | I tuoi superpoteri crescono: grado II! · I tuoi superpoteri sono al massimo: grado III! |
| `superpoteri-prossimo` | Dal livello { $livello }: { $effetto } |
| `consiglio-stelle` | Stella gialla: schiva! Stella azzurra: colpisci! |

## 8. Sounds (`audio.ron`, no files)

Three entries per kind as today: `<key>` when struck, `<key>-voce`, `<key>-cade`. A kind without an entry uses that of its family (E18, five lines in `names()`).
E15 makes the nine **voices** new, two takes each, and lets most of the others borrow: `(like: "drone_segatore", speed: 0.8)` plays existing
waves slower, which costs no loading. Giaguaro: a breath that ends in a hiss. Trivella: a motor that races up. Radici: wood that cracks. Pianta: wet
snap. Torretta: a rising whistle, so that the shot can be heard coming. Pietra: stone on stone. Mapinguari: a howl with a second, lower voice from the belly.
Colosso: diesel and a horn. Re: gurgling laughter. A new mood `boss` under `music` (the name that `docs/design/adventure.md` reserves): the drums of the fight, slower and lower, while `BossFight` is set.

## 9. What it costs, and the balance

| | Today, at most | With this design |
|---|---|---|
| Enemies at once | 6 | 6; with a boss 1 + 3 |
| Draw calls (body 1, shadow 1, star 1, ring or ray 1, shots) | about 19 (counted) | ambush ≤ 23, boss fight ≤ 17 (counted); ADR-001 allows 60 for heroes, enemies, effects and display |
| Triangles with shadows | 6 × 8 000 × 2 = 96 000 | the same; boss ≤ 16 000 + 3 × 8 000 = 80 000 |
| Loading | 3 surfaces, 3 models in code | 3 surfaces, 12 files of together about 3 MB (estimate: 32 bytes a vertex) |
| Way-finding | one search per step for all | the same; `Rooted` kinds need none |

**Balance** (`crates/ai/tests/balance.rs`). New opponents `Against::Duel(kind)` and `Against::Boss(kind)`, `LONGEST` 240 s for bosses. The scripted player
strikes at exposed enemies first, and steps out of a ring or a line with the same 60 % with which he dodges. The bands of the base game stay
the gate for ambushes and guards at every level. `Duel` is one enemy alone on Medio: a new kind takes less life than a mud troll and more than a spider.
A first try for the bosses is done: the simulation of today with **one mud troll that has the life of a boss (1 600) and pauses a third shorter**, alone, without openings and helpers.
12 fights for each of the eight weapons at two levels; the seconds are those of the simulation.

| Won, mean (weakest to strongest weapon), seconds | Facile | Medio | Difficile |
|---|---|---|---|
| Who knows the game | 100 % · 41 to 60 s | 80 % (8 to 100) · 66 to 100 s | 58 % (0 to 100) · 39 to 123 s |
| Who is new to it | 70 % (17 to 100) · 42 to 111 s | 14 % (0 to 58) | 2 % (0 to 17) |
| **Band for the three bosses**, mean of the weapons | ≥ 95 %, new ≥ 75 % | 50 to 85 % | 25 to 65 % |
| **and no weapon below** | 80 %, new 50 % | 25 % | 10 % |

With seven tenths of that damage and the pauses of today it was too easy on Medio (88 to 95 %). With 15 % more damage and still shorter pauses the mean stayed
near 76 %: Toro won everything as before, and the Bastone delle Maree fell to 0 and 33 %. So **strength widens the gap between the weapons, it does not make the
fight better**. What closes it is time: the openings, the pillars, and the Linfa of `docs/design/adventure.md` (three flasks of 40 %), which the scripted player drinks
below 40 % of his life, in boss fights only. All damage stays below 40, as the test in `species.rs` demands: on Medio nobody falls to two blows.

## 10. Items

Minutes are for one builder with tests. Everybody runs `clippy`, `cargo test` and `fmt` of his crates; listed is only the test that counts.
Who builds a body works in his own file `src/kinds/<file>.rs` and looks at it with `cargo run -p ts_enemies --example <file>`, which takes it in by `#[path]`; the
crate does not know the file yet, so nobody is held up while it does not compile. At the end he bakes it (`--example bake -- <kind>`), and the integrator changes the
arms of this kind in `kinds/mod.rs` from borrowed to its own. The slow fights in `trials.rs` stay with the three old kinds (the tests of the crate take 79 s today).

| Id | Title | Owns | Min | Needs | The player notices · the test |
|---|---|---|---|---|---|
| E1 | Ground, in one step with A0, C1 and K0 of the other designs: `Progress.bosses_defeated`, step to version 3, `BossFight`, `Hunted`, `Sound::Voice` | `core`, `contracts`, `save`, the arms of `Voice` in `enemies/kinds/mod.rs` and `audio/lib.rs` | 20 | – | Nothing · a game of version 2 loads with no boss beaten |
| E18 | Everybody is registered: the nine kinds, the types of §2 in `ts_ai`, all numbers and texts of this file, borrowed bodies and sounds | `core/src/cast.rs`, `rules`, `rules.ron`, `enemies.ron`, types in `crates/ai`, `enemies/kinds/mod.rs`, a few lines in `enemies/foes.rs`, `combat/harm.rs`, `audio/lib.rs`, `gioco.ftl`, `hud.ftl` | 60 | E1 | Nothing yet, and that is the point · every kind has name, data, worth, body, sound; the balance test gives the same numbers as before |
| E2 | New ways to fight: `Charge`, `Erupt`, `Beam`, `Rooted`, `exposes`, `armour` | `crates/ai` | 55 | E18 | – · each new form hits who stands still, misses who rolls aside at 90 % of the warning, and then stands open; a charge ends at a trunk; roots spare a platform |
| E3 | Ranks | `crates/arsenal`, `crates/powers`, `powers.ron` | 45 | – | Superpowers grow at level 5 and 10 · no rank is weaker than the one before; a power cast at rank I ends as rank I |
| E4 | Bodies from files: baking, reading, `extern crate self as ts_enemies`, `shape`, `clay`, `rig`, `skin` public | `crates/enemies`, `assets/enemies/` | 55 | E18 | The title comes a little sooner · file and code of a model agree within 1 mm; a damaged file is refused and its kind is not sent; title time before and after |
| E5 | Giaguaro d'Ombra | `kinds/jaguar.rs` | 50 | E2, E4 | Eyes behind him · size, triangles 3 000 to 8 000, lies on the ground when beaten (exists, for all kinds); pictures at 4 m and 12 m |
| E6 | Sentinella Trivella | `kinds/drill.rs` | 50 | E2, E4 | A machine that runs into trees · the same |
| E7 | Troll delle Radici, Troll di Pietra | `kinds/troll_frame.rs`, `roots.rs`, `stone.rs`; as the last step `troll.rs`, which gives its skeleton to `troll_frame.rs` | 60 | E2, E4 | Roots out of the ground; a boulder that stands up · the same; the mud troll stays as he is |
| E8 | Pianta Carnivora, Torretta Laser | `kinds/plant.rs`, `turret.rs` | 55 | E2, E4 | Something sprouts; a red line looks for him · the same |
| E9 | Stalking, rising, phases, and who is sent where | `crates/ai`, `encounters.ron` | 60 | E2 | New enemies from level 3, others in each zone · over 10 000 draws the shares fit the table; levels 1 and 2 draw as today; the jaguar strikes from behind; a boss goes through each phase once |
| E17 | Signs and arrivals: veil, azure star, ring, ray, out of the ground; fills `Scene`, raises `exposed` and `guarded` | `enemies/gleam.rs`, `looks.rs`, `foes.rs`, `ambush.rs` | 55 | E2, E4 | He sees when to strike and where not to stand · a missed attack doubles the next blow; ring and ray lie where the brain has its mark; one film |
| E10 | The boss fight | `enemies/boss.rs`, `ambush.rs`, `foes.rs` | 55 | E9, E17 | The lord of a zone wakes up · begins at the rim, heals when left, falls once, is saved, does not come back after loading; without a landmark nothing happens |
| E11 | Mapinguari | `kinds/mapinguari.rs` | 55 | E7 | The lord of the Tana has his own shape · as E5, up to 16 000 triangles |
| E12 | Colosso Disboscatore | `kinds/colossus.rs` | 60 | E6 | The lord of the Cantiere · the same |
| E13 | Re della Fangaia | `kinds/king.rs` | 45 | E7 | The lord of the Fangaia · the same |
| E14 | Display, and the camera 1.35 times as far away in a boss fight | `crates/hud`, `crates/ui`, `crates/camera`, `camera.ron` | 45 | E3, E18; after A7, A8 | Wide bar with the name of the boss (the small one of the target gives way), dots for the rank, page Superpoteri, tip of the two stars · pictures at 1280 × 720; the bar goes when the boss is gone |
| E15 | Voices | `crates/audio`, `audio.ron` | 50 | E18; after A2 | Everybody has a voice, bosses have music · every kind has a voice of its own; making the waves takes at most 15 % longer than before |
| E16 | Balance | `crates/ai/tests`, `enemies.ron`, `encounters.ron`, `rules.ron`, `powers.ron` | 60 | E3, E9 | Fair fights · the bands of §9 for ambushes, guards, nine duels and three bosses |

| Wave | At the same time | Longest |
|---|---|---|
| 0 | E1, inside the common ground step | 20 min |
| 1 | E3, E18 | 60 min |
| 2 | E2, E4 | 55 min |
| 3 | E5, E6, E7, E8, E9, E17 | 60 min |
| 4 | E10, E11, E12, E13, E16 | 60 min |
| any, when `adventure.md` is through with the crate | E14, E15: nothing here waits for them | 50 min |

That is about four and a half hours with six builders, 15.5 hours of work in all, plus one review per wave. The four ground items (E1, A0 of `adventure.md`, C1 of `picture.md`,
K0 of `movement-and-shipping.md`) change the same crates, so one builder does them together, with one step of the saved game. If time runs short, this goes first:
E8, then the Troll di Pietra in E7, then E13 (the king keeps the mud troll's body in his size and a crown). The three required kinds, E9, E10, E16 and E17 stay.

## 11. Risks

| Risk | Way out, without asking |
|---|---|
| Nine bodies as good as the three of today take longer than planned (the troll has 1 114 lines) | After 60 minutes the body is handed in as it is, or the borrowed one in the right size and with other eyes goes into the game. The fight does not depend on it |
| Twelve kinds, stars and ranks upset the balance | Two rounds of tuning. Then in this order: weight × 0.5 and at most 1 of the kind that breaks a band; boss life × 0.8; rank III as rank II |
| Several builders in `ts_enemies` hold each other up, or the arenas come late | Bodies one after the other in the order E7, E5, E6, E12, E11, E13. Without an arena `boss.rs` takes the spot of the zone that is farthest from all trunks (`Solids::capsules`), at least 60 m from the seed |

## 12. Left out

Being held in a boss's hand, several places to hit on one body, walls around an arena, films at the entrance, climbing and swinging enemies, stronger
variants of a kind, loot, more than six at once, surfaces of their own, fights among the families, a tree of skills. Each would touch three or more crates and
none is needed to make the nine fights different. Healing items belong to the part "adventure".

## 13. What this part needs from others

- **World:** three landmarks with the names above, each a flat circle of 18 m radius without mud pools; no trunks inside but five solid pillars (at least 1.2 m thick,
  5 m high) on a ring of 9 to 11 m with 5 m between them; no platform and no grabbable vine within 22 m of the middle; an altar 35 to 45 m away; the seed of the zone
  at least 60 m away, or its guards join in. The five landmarks of today keep their names.
- **Movement:** a journey (K1, K2) keeps 5 m away from the circle of a boss who still lives, or it wakes him.
- **Adventure:** the Linfa as it is planned there (three flasks of 40 %), or word when that changes, for the simulation; quests may point to a boss with `has_beaten`;
  the guide (A11) names the two stars, the ranks and the bosses.
- **Picture:** 60 draw calls stay free for heroes, enemies, effects and display; the set of shaders stays as it is.
