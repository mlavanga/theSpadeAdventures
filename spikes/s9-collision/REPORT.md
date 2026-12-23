# Spike S9: collision with parry3d

## Question

Can parry3d carry the game's collision as plan 6.3 intends (a kinematic capsule over a heightfield and capsules for
trunks and branches, no physics engine), and what does one 60 Hz step cost natively and in WebAssembly?

## Answer

**Yes, and it is cheap.** The heavy load case, one hero with ten enemies and the camera probe, takes **40 µs per step in
Chrome** on average and 70 µs at p99. The goal was 1 ms: the case uses 4 % of it, and 1 % of the 4 ms that the plan
allows for the whole simulation. Natively it takes 36 µs.

- parry3d is right for the shapes, the BVH, the heightfield and the closest points between shapes. Its **ready-made
  shape casts are not**: each costs about 45 times as much as the sweep written here, and level casts that are longer
  than a cell of the heightfield miss contacts. The replacement has 160 lines (`src/sweep.rs`).
- **The hard part is the way on after a contact**, not the sweep. The first controller answered one contact after the
  other. A review found heroes caught for good between a bank and a trunk, and runners who stopped dead on open ground.
  The repaired one weighs all contacts of a place together (160 lines, `src/contacts.rs`).
- **Rounding adds up.** A second review found that a hero with a steady input slowly sank into what he touched, the
  faster the farther he was from the origin: up to 73 mm in three minutes at 500 m, and 282 mm at 1 km. Now every step
  begins by restoring the gap around him. A steady input keeps more than 9 of the 10 mm free, however long it lasts,
  up to 1 km from the origin. Everything below was measured with both repairs, unless it says otherwise.
- Native and WebAssembly builds reach **the same state, bit for bit**. The feature `enhanced-determinism` is not needed
  and not recommended.

## Numbers

Microseconds per step, measured on 2026-12-23 at 19:14 UTC on the development laptop (Core i7-10610U, 8 threads, 15 GB,
Linux 7.0, Chrome 155) on mains power (`/sys/class/power_supply/AC/online` was 1). In the second before the run and in
the second after it the processor was 1 % busy and no compiler ran. Other agents were active on that evening, and the
evidence runner has not repeated the numbers yet, so they are indicative.

| Case in `bench.json` | Native average | Native p99 | Wasm average | Wasm p50 | Wasm p99 | Wasm longest | Longest, repeated |
|---|---:|---:|---:|---:|---:|---:|---:|
| `cold_start_hero_10_enemies_camera` | 33.3 | 57.7 | 80.1 | 85.0 | 340 | 340 | 340 |
| `run_among_trunks` | 3.88 | 7.65 | 4.78 | 4.08 | 9.42 | 16.3 | 9.67 |
| `branch_run_and_drop` | 0.87 | 2.56 | 0.95 | 0.42 | 2.83 | 3.58 | 2.75 |
| `swing_20_m_s` | 0.37 | 0.66 | 0.39 | 0.42 | 0.75 | 1.42 | 1.08 |
| `stand_still` | 1.73 | 1.92 | 1.69 | 1.67 | 1.92 | 2.42 | 1.75 |
| `camera_probe` | 0.51 | 0.67 | 0.50 | 0.50 | 0.75 | 1.00 | 0.67 |
| `load_one_hero` | 1.78 | 6.32 | 1.91 | 0.58 | 6.92 | 8.08 | 7.83 |
| **`load_hero_10_enemies_camera`** | **35.9** | **60.7** | **39.5** | **40.0** | **70.0** | **105** | **85.0** |
| `sweep_10_cm_own` | 0.80 | 1.00 | 0.83 | 0.90 | 1.10 | 1.30 | 1.00 |
| `sweep_10_cm_own_among_20_branches` | 0.68 | 0.76 | 0.93 | 0.90 | 1.10 | 1.50 | 1.00 |
| `sweep_10_cm_library` | 31.0 | 48.8 | 37.2 | 38.5 | 56.5 | 59.0 | 56.5 |
| `build_bvh` | 116 | 118 | 230 | 231 | 237 | 238 | 232 |
| `build_heightfield` | 32.6 | 32.8 | 15.9 | 15.5 | 18.5 | 19.5 | 16.5 |

- **Percentiles:** steps are timed in blocks, a block counts with its mean per step, and the percentiles are taken over
  the blocks by nearest rank. The heavy case and the cold start have blocks of one step, so their p99 and longest belong
  to single steps. The other scenes have blocks of 60 steps, the two own sweeps of 50, the last three rows of 10.
- **Clock:** the page is served with the isolation headers of plan 6.6, which make Chrome's clock tick every 5 µs
  instead of every 100 µs. One reading ends a block and begins the next, so the averages are not rounded.
- **Longest, repeated:** three passes do exactly the same work, and here every block counts with its fastest pass. What
  the longest block has beyond it did not come from the collision code.
- **Spread:** for the heavy case in Chrome, two undisturbed runs gave 39.0 and 39.5 µs on average and 65 and 70 µs at
  p99, two with some other work 39.4 and 41.1 µs and 70 µs. With all threads busy, the controller before the repair
  needed 80 instead of 35 µs.
- **Price of the repair:** old and new controller ran natively in turn, six times each in about a minute. The fastest
  runs of the heavy case took 31.0 and 34.5 µs, 11 % more. A step needs only 28 sweeps instead of 32, but each takes 15 %
  longer, because it makes sure that a surface which it touches is really in the way.
- **First second:** until the browser has optimised the code, single steps took up to 0.46 ms in four runs. Before the
  repair, while other builds kept all threads busy, one took 42 ms. A few steps behind the loading screen hide this.
- **Density:** a sweep past twenty branches costs 0.9 µs in the browser, one from the usual places of a runner 0.8 µs. A
  denser forest changes little.
- **Other bundles:** `wasm-opt -O2` halves the module (348 instead of 673 kB) and changes neither the speed (38 to 40 µs,
  without it 38 to 41 µs) nor the states. Firefox 151 reaches the same states and needs 43 µs on average; its clock is
  too coarse for percentiles.

Building the collision of a 64 m tile takes 0.25 ms in the browser (230 µs for the BVH, 16 µs for the heightfield) and
0.15 ms natively, so chunks can be built while streaming. In memory it has 83 kB for 129 × 129 heights, 14 kB for 500
capsules and 36 kB for the BVH (40 kB natively): 34 MB for all 256 tiles of a square kilometre.

## How to repeat it

From the repository root, with `cargo` on the PATH. The benchmark finds `cargo` by itself.

```
cargo clippy -p spike-s9-collision --all-targets -- -D warnings
cargo clippy --target wasm32-unknown-unknown --profile web -p spike-s9-collision -- -D warnings
cargo fmt -p spike-s9-collision --check
cargo test -p spike-s9-collision
cargo tree -p spike-s9-collision                                       # names no engine crate
node spikes/s9-collision/bench.mjs --out artifacts/M0/s9-collision     # both targets, writes bench.json; 1 min plus the wait for the lock
cargo test --release -p spike-s9-collision -- --ignored --nocapture    # long run, long search, table of the ready-made casts; 2 min
```

`bench.mjs` builds both programs and takes `target/browser.lock` itself, or uses the one it was started under. Then it
waits up to 30 s for a quiet moment. It ends with 0 only if both targets delivered every case and each repeats its own
states.

## What was built

One seeded tile of 64 m: 129 × 129 heights with hills and an embankment too steep to climb, 70 trunks of 0.3 to 3 m
radius, 260 branches and 170 roots. The hero has a radius of 0.35 m, is 1.8 m high, and is limited to slopes of 50° and
steps of 35 cm.

1. **Search once per step** (`world.rs`): the BVH and the heightfield copy everything near the whole step into a reused
   buffer. A counting allocator saw no heap allocation in 60,000 steps of any case.
2. **Sweep on cores** (`sweep.rs`): a capsule is a segment with a distance to keep. The closest points of two segments,
   or of a point and a triangle, have closed solutions. The sweep advances by the free distance until it touches, so it
   cannot jump over anything.
3. **All contacts of a place together** (`contacts.rs`): every solid is convex, so whatever touches the hero at one place
   decides on every straight way out of it. The list has room for 16 contacts: six for the triangles that can meet at a
   sample of the terrain, the rest for trunks, branches and roots. At most 8 have been seen.
4. **Restore, move, step, slide, settle** (`mover.rs`): a step begins by moving the hero out of everything that he has
   come more than 0.3 mm too close to. Then he goes on until 10 mm before a contact, lists what touches him there and
   takes the first way that none of it blocks: straight on, over a low step, or along the line where two surfaces meet.
   A step has at most four such pieces, and four more for settling on the ground.

The heavy case makes 12 searches and 28 sweeps per step, and lists the contacts of a place about twice. These rules are
easy to miss. Each has a test that turns red without it:

- **Weigh all contacts of a place together.** Whoever slides along the last contact only is sent from one surface into
  the next until his slides are used up. He does not move, and the next step does the same again. This held heroes for
  good between a bank and a trunk, and stopped runners on gentle, open ground just in front of a sample, where up to six
  triangles meet.
- **The way out can be the line between any two surfaces:** ground and wall, two walls, or a bank and a trunk that leans
  over the hero. The small lift that keeps him off them (0.1 mm per metre) has to follow the normals of both. Straight
  up, it leads into the surface that leans over him.
- **The choice of the way and the sweep must agree on what blocks.** Otherwise the sweep refuses the chosen way at once,
  and the next step chooses it again. So a sweep stops only at a surface that the path would enter by 0.1 mm, and two
  surfaces count as one only if they are parallel to within 0.0006°. With 0.06° runners stopped again.
- **Restore the gap at the start of every step.** The position is rounded to 0.03 mm at 500 m from the origin and to
  0.06 mm at 1 km. A steady input rounds it the same way in every step, and a sweep lets a body that is already too close
  slide on. Nothing else ever brings him back out.
- **Restore it to all surfaces at once.** In a corner the way out of one surface leads into the next, and there the sweep
  ends it. Heroes who left only the deepest contact still sank up to 20 mm into corners.
- **Restore only what goes beyond the sweep**, which itself can end 0.2 mm too close. If that is taken back as well, a hero
  who stands on two surfaces creeps away for good: up from the one, down onto the other, and so on.
- **Skip triangles whose plane is not approached.** Otherwise the hero catches on the borders between triangles that he
  slides over. This helps while he slides over one plane. In front of a sample he approaches several, and only the first
  rule helps.
- **Two steep faces can carry together.** A hero who falls into a fork or a ravine touches only faces that are too steep
  to stand on. Without this rule 9 of 20,000 falls into the canopy never ended, with it none. The line between two steep
  faces is a way only if both push him up. Otherwise he climbs it a little, slides back and trembles.
- **A wall must not end a jump.** At the start of a jump the hero still touches the ground. A contact with a wall at that
  moment lists the ground too, and it may count only if he moves towards it.
- **Air control must be weaker than gravity on the steepest slope** (8 against 11.7 m/s²), or steering climbs any wall.

## Correctness

Distances are checked by brute force in double precision (`tests/reference`), which shares no query code with the crate.
It also decides whether a way is open: 72 directions with 47 slopes each, 60 cm long, on which 9.9 of the 10 mm around
the hero stay free. Only whether he could stand on that way is asked of the controller.

| Criterion | Test | Result |
|---|---|---|
| At 25 m/s never through a trunk of 0.3 m radius | 2,000 shots, every step and every crossing | passes |
| Never more than 1 cm inside, never below the terrain | 3 tiles × 10,000 random steps, throws up to 25 m/s, at the origin and 1 km out | passes |
| The same, longer | 80 tiles × 20,000 steps (`--ignored`) | passes, 9.5 of the 10 mm always free |
| Stays on a branch, drops off its end | 60 random branches, up to 25 cm beside the ridge | passes |
| Slope limit | 5° to 48° climbed at full speed; 52°, 60° and 75° never, not even in the air | passes |
| Open ground below the limit never stops a runner | 200 runs over hills of 25°; 600 over five shapes with slopes up to 1°, 20° and 49.95° | passes; in the 600, every half second brings at least 40 % of the wish (a slope of 50° alone leaves 64 %) |
| Steps | roots up to 30 cm are stepped over, logs of 80 cm and more block | passes |
| Standing still | 40 places at the origin and 1 km out, 600 steps, the position stays equal | passes |
| Camera | 400 probes, within 5 mm of brute force | passes |
| Forks and ravines carry the hero, and he can walk out | 100 forks, to the front and to the back; one ravine up, down and at an angle | passes |
| He can walk out between a bank and a trunk | 144 passages with trunks that lean away or up to 20° over him, both ways; the 4 places of the review | passes |
| He is held only where no way is open | 924 places in thickets and tiles, compared with brute force | passes |
| The same, longer | 22,218 places in 1,200 thickets; 6.5 h of running through 80 tiles (`--ignored`) | passes; in the tiles he gets away from every place |
| Narrow gaps | 100 gaps wider than the hero with his skin, by 0.1 mm at the origin and by 0.3 mm 1 km out | passes |
| A jump beside a wall | 200 jumps | passes, all higher than 1 m |
| Whoever gets nowhere stands still | 20 minutes in 8 tiles | passes; 0.5 % of such steps tremble, before the repair 53 % |
| One sweep 1 km from the origin | 2,000 sweeps, within 1 mm. This says nothing about many steps in a row | passes |
| Same seed and input, same hash | 7 scenes | passes |

The thickets are steep, rough ground full of leaning trunks, roots and low branches, made only to find corners. With the
controller before the repair, all eight tests in `tests/stuck.rs` that run by default fail.

Seventeen deliberate defects each turned at least one test red. Eleven leave out or bend a rule of the list above:

- room for three contacts only,
- no line between two walls, no lift, a lift straight up,
- planes 0.06° apart as one, a sweep without tolerance,
- triangles whose plane is not approached count,
- two steep faces never carry, lines count although they carry nobody,
- a jump can end where it begins, air control of 13 m/s².

The others are moving on past a contact in the air, no steps, a limit of 53°, contacts up to 1 mm away, a climb that
follows the last gentle surface instead of the steepest, and hits on triangles that point away from the nearest point.

One-off searches with a throw-away program, which is not in the repository: 27,000 runs over 18 kinds of open ground
without a stop, 20,000 starts just in front of a sample without one that was held, and 3.8 million slides after a first
contact, of which the sweep refused none.

### Where he still cannot go on

- **Holes.** Walls steeper than 50° and higher than a step hold him until he jumps. 299 places in the thickets are such
  holes, none in the tiles. Some have a straight way out through the air above their floor, which nobody can walk.
- **Corners at the foot of a steep bank.** The foot follows the triangles of the terrain in a zigzag. Of 3,200 runners who
  pressed against such a bank at an angle, 32 % got less than 30 % of the way along it (before the repair 47 %; same
  throw-away program). They have to turn away: in the tiles this freed every runner who no longer got on.
- **Diagonal ways up a bank** that is steeper than the limit, even if the way itself is not. This is the slope limit.

## The ready-made casts of parry3d 0.31.1

`query::cast_shapes` against the heightfield and a compound of all capsules, compared with the own sweep and brute force
(`tests/library.rs`). Each row has 3,000 paths in any direction and the same paths made exactly level, all starting next
to something solid:

| Length of the path | Missed, any slope | Deepest inside a solid | Missed, exactly level | Deepest inside a solid |
|---|---:|---:|---:|---:|
| 10 cm (one step at 6 m/s) | 0 of 198 | 0.6 mm | 0 of 135 | 1.3 mm |
| 42 cm (one step at 25 m/s) | 0 of 905 | 0.6 mm | 0 of 585 | 3.1 mm |
| 2 m | 1 of 1,460 | 88 mm | 148 of 1,263 | 62 mm |
| 6 m (camera) | 0 of 1,844 | 108 mm | 331 of 1,851 | 360 mm |

Two defects in `query/shape_cast/shape_cast_heightfield_shape.rs` explain the lower half. Each has a test that turns red
when an update repairs it:

- `if ray.dir.y == 0.0 { return Ok(best_hit); }` ends an exactly level cast after the first block of cells.
- A cast that goes on towards larger x or z skips the first new row of cells: it tests row `end` of a range whose last
  row is `end - 1`.

For the steps of a runner these casts are right, but slow: at 37 µs each in the browser, the 28 sweeps of the heavy case
would need about 1 ms.

One smaller surprise: for axes that are almost parallel (below 0.04°), parry3d's closest points of two segments are
wrong by up to 0.8 mm. The gap of 10 mm absorbs it.

## Determinism

One minute of every case in each of four tiles, and 40,000 casts and 40,000 contacts between turned shapes, give equal
hashes

- in two runs of the same build, natively and in Chrome (required),
- natively and in WebAssembly, in Chrome and in Firefox, with and without `wasm-opt`,
- in the `dev` and the `release` profile.

This holds because everything is made of + − × ÷ and square roots, which every target rounds in the same way. It ends as
soon as simulation code calls `sin`, `cos`, `powf`, `hypot` or the like from the standard library: those have to come
from `libm`. `usize` is another trap, because it has 32 bits in the browser: the remainder of a random `u64` has to be
taken before the conversion (`Rng::below`).

It also depends on the instruction set of the native build. glam's vector types fuse a multiplication and an addition,
with one rounding instead of two, when an x86-64 build enables `fma` (for example through `target-cpu=native`), and
always on ARM. Such a build may leave the states of the browser wherever quaternions take part. The project sets no such
option. This comes from reading glam 0.33.12 (`src/sse2.rs`, `src/f32/neon/quat.rs`) and was not measured.

**`enhanced-determinism` is not recommended.** Resolved in a scratch crate outside the workspace, it switches on `libm`
and `scalar-math` of the glam that the engine shares. 46 of the 64 engine crates in our tree use glam and would be
compiled again in every profile, and matrices, quaternions and aligned vectors would lose their vector instructions in
the whole game. It would help only if native builds for ARM or with `fma` ever had to reach the same states as the
browser.

## Not verified

- **Borders between tiles.** A step near a border has to search up to four tiles.
- **Characters against each other**, moving solids, and trunks that fall.
- **Jumping, climbing and water:** the controller only runs, falls, flies and swings.
- **The real forest.** Trunks are single capsules here. Buttresses and hollows need several, or a mesh, which was not
  measured.
- **Feet on slopes:** the round end of the capsule touches a slope beside its lowest point, so that point hovers above
  the ground: 7 cm at 30° and 21 cm at 50°. The visible hero has to be placed on the terrain, not at the lowest point.
- **Other processors:** only x86-64 with its basic instruction set, and WebAssembly on it, were compared. See the note
  on ARM and `fma` above.

## Recommendation for ADR-005

1. **No physics engine.** parry3d 0.31.1 supplies shapes, BVH, heightfield and closest points. Sweep and controller are
   ours.
2. **Do not call `cast_shapes` on a heightfield.** `cast_ray` and the other queries on heightfields were not examined:
   test them against brute force before use.
3. **One engine-free crate for all of it**, for example `crates/collision`: solids of a chunk, search, sweep, probe,
   controller. `ts_world` fills it; `ts_player`, `ts_enemies`, `ts_camera` and `ts_combat` ask it. Engine crates may not
   depend on each other (plan 6.2), so it cannot live in one of them.
4. **Take the tests along with the controller**, above all `tests/stuck.rs`. Tests that only look for penetration did not
   notice that heroes were caught. Every change of the sliding rules has to pass the search for missed ways.
5. **Reserve 0.2 ms** of the 4 ms for collision in the browser instead of 1 ms. At 30 fps a frame holds two steps, which
   is 0.14 ms at p99. Every enemy can use the controller of the hero, without a cheaper version for the distance.
6. **Build terrain that leaves no doubt:** banks clearly above or below 50°, and no pits that are steeper than that and
   deeper than a step, unless a jump leads out of them.
7. **Leave `enhanced-determinism` off**, and set neither `target-cpu` nor `fma` for native builds. Keep `sin`, `cos` and
   their relatives out of the simulation or take them from `libm`, and compare the state hash of the native and the
   browser build in the end-to-end tests.
8. **Single precision is good enough up to 1 km from the origin, but only because every step restores the gap.** That one
   sweep is exact there proves nothing about minutes of play. Whatever else moves the hero later (climbing, water, a moving
   platform) has to restore the gap as well. Put the origin in the middle of the map, so that no coordinate exceeds
   500 m: it halves the rounding. Ask terrain in the coordinates of its tile, which is how parry3d stores it. Keeping the
   *positions* relative to a tile is not needed, and would not be enough on its own: even at the origin, the controller
   without the repair lost up to 5 of its 10 mm in three minutes.

The numbers of the controller (`BODY` in `mover.rs`) are constants only because this is a spike. In the game they belong
in `assets/data/`.
