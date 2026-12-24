# The picture (rest of M2, and M6.2)

Design of 24 December 2026, for builders who have not seen the code. No code of the game was changed for it.
*Measured* numbers come from `artifacts/B/round-2/speed3/chrome.json` (quiet laptop) or from the spike reports. *Counted* numbers were
counted today with throw-away programs over the game's own forest and pictures. **Every other time is an estimate**; the item that needs it measures it.

## 1. What decides everything: the graphics chip is full

| Scene in Chrome (*measured*) | Chip per frame | 3D image | Reach (1.00 = forest up to 117 m) |
|---|---|---|---|
| look around | 15.8 ms | 1338 x 754 | 1.00 |
| run | 16.1 ms | 1280 x 720 | 1.00 |
| climb | 16.2 ms | 1280 x 720 | 0.77 |
| swing | 16.1 ms | 1280 x 720 | **0.58** |
| fight | 15.4 ms | 1280 x 720 | **0.50**: forest ends at 58 m, no light shafts, no pollen (`air: 0.0` in `graphics.ron`) |

The governor (`crates/quality`) turns every saved millisecond into a better picture by itself. So: **first win time, then spend it, and put
everything that can be put there into vertices, baked colours and data, which cost the chip next to nothing.** The main thread is full as well
(game 8.7 to 11.2 ms, drawing 5.2 to 5.7 ms *measured*): no item may add more than 20 draw calls.

**Where time is wasted** (*counted*: six views, 480 x 270, holes of leaves simulated; how often a pixel is shaded):

| Order of drawing | Solids + leaves at reach 1.00 | at reach 0.58 |
|---|---|---|
| Today: by material and number of the mesh | 1.21 + 1.47 | 1.02 + 1.29 |
| By rings of distance (8, 16, 32, 64 m) | 1.01 + 1.31 | 0.90 + 1.18 |
| Exactly from near to far | 0.97 + 1.28 | 0.89 + 1.18 |

And only 46 % of what a leaf card covers is leaf (twigs of the crowns: 41 %); the rest is shaded and thrown away. If each picture has its own width at foot,
middle and tip, the cards get 23 % smaller, those of the crowns 29 %. **R1 and F1 together save about a quarter of all shaded pixels of the forest**, perhaps 1 to 2 ms.

"Extremely realistic" like a photograph is out of reach on this chip in WebGL2, and we should not promise it. In reach is a rich forest in which light, matter and people
belong together. Aim: 4 for every line of the judges in the browser, 4 on average for T2 (plan §7).

## 2. What a critical eye sees, and the cure, in order of gain per effort

| | Line (last mark) | Seen in the pictures (`chrome2`, `chrome-films`) | Cure | Item | Chip (estimate) |
|---|---|---|---|---|---|
| 1 | Steadiness 3, light 3.5 | In swings and fights the forest ends early and the air is empty | Draw near things first, leaf cards cut to their leaves | R1, F1, M1 | **-1 to -2 ms** |
| 2 | Light 3.5 | Milky grey over everything, no real dark, no glow around bright gaps | Grading in the finish pass, haze dark away from the sun, a small glow | R2 | +0.3 to 0.6 |
| 3 | Plants 3 | Neon yellow-green; every leaf equally bright; crowns are flat pads; plants look pasted on the ground | Colours, dark inside, round crowns, shade below plants: all in vertex colours | F2 | 0 |
| 4 | Characters 3 | Even plastic cloth without folds, nothing dark under belt and hood; the light spots of the forest pass them by; stiff hair | New pictures, a shader of their own, hair on joints | H1, M4, H2 | about 0 |
| 5 | Materials 3 | The ground is a flat, smeared carpet (`08-corsa-08.png`): no leaf, twig or wet place lies on it | Blend by height, clearer at flat angles, wetness, litter as geometry | M2, F3 | +0.3 to 0.5 |
| 6 | Materials 3 | Trunks are smooth cones; the big one in `09-drone` stands on the ground like a cup | Ribs, roots, bark of different size and colour | F3 | 0 |
| 7 | Plants 3 | Wind of 4.5 cm that moves whole twigs: the forest stands still | Foot fixed, tip moves, gusts run through the forest | M3 | 0 |
| 8 | Vines 3 | Grab vine is a regular green plastic rope with huge flat petals; lianas are straight black lines | Uneven strands, fibres, small leaves; lianas that sag | F4 | 0 |
| 9 | (water) | There is none, only nine mud pools with painted reflections | Section 4 | M5 | about 0: it replaces ground |
| 10 | Effects 3.5 | Runes and cracks glow but light nothing | A soft light on the ground below each | L1 | +0.1 |
| 11 | Steadiness 3 | Fine leaves shimmer at 720 lines | Less contrast in far leaves (M3), more pixels (R1, F1), TAA in T2 | M3, M6 | 0 |

**If time runs out, build in this order and stop anywhere:** R1, F1, F2, R2, H1, M2, F3, M4, M3, F4, M5, L1, H2, M1, M6, R3, G1.
M1 stands in the first wave of §6 only because its lane has nothing else to do there.

## 3. First half: how each cure works

**Near things first (R1).** The engine sorts solid meshes by pipeline, material and number of the mesh, never by distance
(`bevy_render-0.20.1/src/batching/mod.rs`, `sort_binned_render_phase`). `ViewBinnedRenderPhases<Opaque3d>` and `<AlphaMask3d>` are public, and in the browser
every forest mesh is in `batchable_meshes`. A system `nearest_first` (new file `crates/render/src/order.rs`) in `RenderSystems::PhaseSort`, after the engine's one, sorts
that map again: first by ring, inside a ring by the engine's key, so that the pipeline changes at most five times as often as now. The middle of a mesh is `center` in
`RenderMeshInstanceShared`, in the mesh's own space; the public `get_mesh_instance_world_from_local` (`bevy_pbr/src/material.rs`) brings it into the world, as the engine does it for
transparent things. The desktop program draws with `multidrawable_meshes`; leave those alone.

**Leaf cards cut to their leaves (F1).** `Geometry::shoot()` draws every card as wide as the picture. New table beside `top(leaf)` in `crates/flora/src/geometry.rs`: for each of the 16 pictures the left and
right limit at foot, middle and tip. A new option of `tools/surfaces/bake.py` prints it from `plants.jpg`, so that no leaf pixel is cut off. Far level: only foot and tip, no new corners (12 % smaller). The two
nearer levels: one more row of corners (23 %), if the test in `crates/world/src/stream/tests.rs` (600 000 triangles) still holds, otherwise only the nearest one.

**Simpler far surfaces (M1).** A solid pixel takes 6 lookups and 1 or 4 taps of the shadow. Beyond the first level of detail (16 m x reach) nobody sees the relief of moss.
New `Kind::Far` in `surface.rs`: two base lookups, one slope, one gap, one tap; moss comes from the vertex value `normal.a` with the mean of the pattern.
`Kind::Solid` fades pattern and second slope out between 0.7 and 1.0 of that distance, so the change of level is not seen. `ts_world` marks the
meshes of the two coarser levels with `Coarse`. **Kept only if `cost` (see §6) shows at least 0.3 ms.**

**Light (R2).** All in `finish.wesl`, which already touches every pixel once, plus one lookup for the glow:

| Block in `graphics.ron` | Start value | Meaning |
|---|---|---|
| `grade` (new) | `(contrast: 1.12, black: 0.012, shade: (0.93, 1.00, 1.06), sunny: (1.05, 1.00, 0.92), color: 1.04)` | S-curve, darkest value, tint of dark and bright parts, saturation |
| `glow` (new) | `(from: 0.72, strength: 0.20)` | What is brighter than `from` spreads. `strength: 0` switches both passes off |
| `light.haze`, `light.cool` | a third darker and greener than (0.34, 0.42, 0.33) and (0.16, 0.28, 0.28); `glare` stays | Bright only towards the sun, so far trunks become dark shapes instead of grey ones |

The glow is ours (`glow.rs`, `glow.wesl`): one pass that picks and shrinks to a quarter of width and height, one that blurs. The engine's bloom needs an HDR camera
and cost about 4 ms (*measured*, S2). `Finish` gets three more `vec4`. The interface is drawn later and stays as it is.

**Ground near the eye (M2).** (a) `base` and `again` are blended by their heights (alpha) instead of being multiplied: whole leaves and clods stay whole.
(b) Column `anisotropy` in the coats: 8 for the ground, 4 for bark, 2 elsewhere (today 2 for all, `pictures.rs`). (c) **Wetness**: the alpha
of the vertex colours of solids is always 255 today (`tint()`), so it is free. 255 = dry, 0 = wet: up to 45 % darker, glossy, puddles where the
relief is low (the rule that `POOL` has now). (d) `light.wesl`: picture numbers 16 to 31 mean the same 16 leaves, but lying still, for litter.

**Leaves and wind (M3).** `hang()` returns 1.0 for whole twigs today. New: 0 at the foot of the card (`v` = 1), 1 at its tip. `sway()` adds three movements: a slow
one of the bough (9 cm, 0.25 Hz), a quick one of the leaf (1.2 cm, 4 Hz) and a gust front that runs through the forest at 6 m/s and
multiplies both by 0.35 to 1.6. Only sines in the vertex shader. The shadow shader imports the same functions, so shadows move along. The contrast `top` fades with
distance against the shimmer. New block `wind` in `surfaces.ron`; `Light` grows from 12 to 13 rows, and the test that compares both sides with it.

**Crowns and plants (F2).** In `plants.rs`, no new triangles: `open` from 0.35 to 1 instead of 0.66 to 1, and lower inside the crown darker; brightness along a shoot
0.40 + 0.60 x share instead of 0.58 + 0.42 x share; shoot length 0.7 to 1.3, one in three upwards, some hanging, so that pads become round. Colours in `looks`:
red at most 0.8 of green, green at most 0.75 (today up to (0.96, 0.98, 0.44)). `ground()` in `draw.rs` darkens its 1 m grid to 0.65 under groups of plants.
Thickets and bare places alternate (`Habit::group`, `spread`) instead of an even sprinkling.

**Litter and trunks (F3).** Only in the finest level, inside the `Foliage` and `Wood` meshes, so no draw call: about 60 fallen leaves (`Ficus`, `Dock`, brown,
6 to 14 cm, tilted by 10 to 35 degrees, numbers 16 to 31) and 10 twigs per cell of 14 m, most of them at trunks and in hollows: about 200 triangles per cell, 2 000 in the
picture. Trunks thicker than 0.5 m get a foot of at least 1.25 x their radius in the lowest 0.8 m, sunk 0.3 m into the ground
(`Slice::reach`, `flare`, `SWELL`), three to five ribs up to 4 m, and their own bark: size 0.8 to 1.3, brightness +-15 %, moss on one side.

**Vines (F4).** `vine.rs`, `rope()`: radius +-25 %, twist 2.4 to 4.8, bark-brown strands with one green one, leaves of 10 to 20 cm (wreath today 34 to 46), nine flowers of 12 to 18 cm (today five
of 22 to 31). It must stay easy to find: the glow of `Kind::Glowing` stays. `lianas()` in `plants.rs`: more of them sag between two branches instead of hanging straight, with uneven thickness and leaves.

**Heroes: pictures (H1).** In `spikes/s7-character/tools/lib/heroes` (`canvas.mjs`, `flesh.mjs`, `stuff.mjs`), written into the same textures of the same size: darkness
in corners (rays from the assembled figure, blended over the vertices), folds at belt, elbows, knees and hood in colour and relief, weave of 1.5 mm, worn edges, dirt at the hem; skin with
pores and redder cheeks, ears and knuckles, glossier nose and forehead; hair darker at the root, with single strands.

**Heroes: a shader of their own (M4).** They use the engine's `StandardMaterial`, which knows neither the spots of light nor the haze of the forest. New `FigureMaterial`
(`crates/materials/src/figure.rs`, `figure.wesl`): vertex shader with the engine's skinning, then the light of the forest (`Light`, gap pattern, four shadow taps, `air_before`). By the name of
the mesh: `cloth` with a soft bright edge, `flesh` with light that goes around and turns red before the dark, hair with a highlight, `kit` with gloss from its picture. A system replaces the material on every
mesh below a `Figure`, and below a `Person` of `adventure.md`, and takes its pictures over. Relief without tangents, as `tilt()` does it. Enemies keep the engine's material and `crates/render/src/around.rs`.

**Hair (H2).** `dress.rs` moves the chains `tail_front_0..2` and `tail_back_0..2`. The tool adds joints `hair_left_0..2`, `hair_right_0..2`, `hair_back_0..2` where hair hangs (Ambra's braids, Iara's hair); `dress.rs`
gets them as more names of the same thing. Sleeves stay as they are.

**Effects that light (L1).** A message `Shine` per frame and light; `ts_materials` takes the eight that matter most and lets `air.wesl` draw a soft bright disc on the ground, as `Feet` draws its dark ones.

## 4. Water for WebGL2 (M5)

**Opaque, no copy of the screen, no blending**: a pixel of water replaces a pixel of ground and costs about the same (6 lookups). New `Kind::Water`, `water.wesl`, `Surface::Water`, `Layer::Water` with
`crates/flora/src/water.rs`; one mesh per cell that has water.

| What one sees | How |
|---|---|
| Ripples, current | One new picture of 512 x 512, painted in `paint.rs` while loading: red and green = slope, blue = trunks and gaps for the mirror, alpha = small leaves and foam. Slope read twice, moving in two directions. `v` runs with the current |
| Bottom | The picture of the ground, shifted by slope x depth, times a colour that swallows light: 0 m clear, 1.2 m nearly black, brown-green like forest water |
| Shore | The mesh reaches 0.4 m under the bank; at depth 0 it looks exactly like the wet ground beside it (M2), so there is no hard edge. A moving line of foam and small leaves from the alpha |
| Mirror | `air_light()` for the sky and the sun's spark, times dark trunks from the blue channel, looked up by direction and moved by place. More mirror at flat angles (Fresnel), less in the shade of crowns. No `atan2` any more, also not for mud |
| Hero in it | Rings around his place, which the shader already knows (`ColorGrading.midtones_range`), and `Effect::Splash` |

Vertex data, `Geometry` unchanged (36 bytes): red = depth / 2.5 m, green = distance to the shore / 3 m, blue = how open the roof is, alpha 255; the shader takes "up" as the normal, so `normal.x` is free for the speed of the current.
It does **not** reflect the real trunks or people one by one; the camera never goes below the surface, and where one can walk it is at most 1 m deep.
The first water is in the middle of the nine pools of the Fangaia (`Land::pools`), so M5 does not wait for rivers and lakes of the new world.

## 5. Second half: T2, T3 and WebGPU

**Decision 1: T1 is finished with R2 and M5.** WebGL2 allows one cascade (S1), so T1 is the bigger rows of today plus glow and water.
**Decision 2: T2 and T3 are built for the desktop program**, because its packages also run on strong computers and need neither a browser nor https.
**Decision 3: the refinement is chosen once, before the first picture**, not moved up and down by the governor: another one means about 30 new shader programs, a standstill of a second or more.

| New table `refinements` in `graphics.ron` | `plain` (T0, T1) | `fine` (T2) | `full` (T3) | What the pinned engine offers |
|---|---|---|---|---|
| Edges | FXAA in the finish pass | TAA, FXAA part off | same | `TemporalAntiAliasing`; its history has the full size of the window |
| `cascades` | 1 | 3 | 4 | `CascadeShadowConfigBuilder::num_cascades`, at most 4 |
| `occlusion` | baked | `Medium` | `High` | `ScreenSpaceAmbientOcclusion`; needs 5 storage textures per stage |
| `contact` | dark spot at the feet | 16 steps, 0.4 m | 24 steps | `ContactShadows`, function `calculate_contact_shadow` |
| `volume` | cards as light shafts | cards | 48 steps, cards off | `VolumetricFog`, `VolumetricLight`, one `FogVolume` around the camera |
| Pixels, reach | as today | every pixel of the window, reach from 2.05 | every pixel, reach 3.00 | rows of `steps` that exist |

TAA and SSAO do not know `MainPassResolutionOverride`, so with `fine` and `full` the governor moves only the reach, and `largest` does not count. If the smallest reach is still too slow for five seconds, *Automatica* goes to `plain`
once and stays there: one short standstill, never a second one.
Left out on purpose: HDR and the engine's bloom (our glow is there; all colours are made for tone mapping in the shader), screen space reflections (deferred rendering), atmosphere (one hardly sees the sky), depth of field, motion blur.

**Who gets what.** `ts_quality` gets `Refinement` and a pure function `Refinement::fitting(self, machine: Machine) -> Refinement` with `Machine { storage_textures: u32, is_webgl: bool, is_strong: bool }` (from `RenderDevice` and `RenderAdapterInfo`).
It removes what the machine cannot do, because one effect too many stops the whole renderer (S1). *Automatica* and *Alta*: `fine` on a separate graphics card or an Apple chip, else `plain` as today. *Ultra* (new): `full`, offered only where it fits. *Bassa*, *Media*: `plain`.
A resource `ts_render::Forced(Refinement)` overrules this for the example `view`.

**Traps, all found in the sources:**

1. With a depth prepass the main pass draws only what the prepass drew. `surface_shadow.wesl` must discard the same pixels as `surface.wesl` (`turned()`, `aside()`, the vine before the camera), or leaves become holes.
   `@if(NORMAL_PREPASS)` tells the prepass of the camera from the shadow map. Both vertex shaders mark the position with `@invariant`.
2. The prepass has to write `normal` and `motion_vector` (copy from `bevy_pbr/src/prepass/prepass.wesl`). For leaves the old place is `sway()` at `globals.time - globals.delta_time`.
3. TAA sets `view.mip_bias`: under `TEMPORAL_JITTER` our shaders use `textureSampleBias`, or the picture gets blurred. `reset` after every jump of the camera (`Surroundings` below 1).
4. `sunlight()` and `soft_shadow()` read only cascade 0: choose with the engine's `get_cascade_index` when `num_cascades` is above 1.
5. SSAO is view binding 17 under `SCREEN_SPACE_AMBIENT_OCCLUSION`. It dims only the light from all sides, by `min` with the baked shade, not twice.

**How it is proven on this laptop, slowly but completely:**

| Proof | Command |
|---|---|
| Code paths and look of T2 and T3 on Vulkan | `cargo run -p thespade --example view -- artifacts/view-t2 ambra fine` (new third argument) |
| They fit into the limits of a browser with WebGPU | The same with `WGPU_SETTINGS_PRIO=webgpu` before it: the engine then asks only for WebGPU's default limits (4 storage textures, 16 pictures per stage), so SSAO must drop out by itself. Read in the source, not tried yet |
| The bundle itself, at the end | Chrome with `--enable-unsafe-webgpu --enable-features=Vulkan` gives a real adapter of this Intel chip (S1, tried on 23 December). Without switches no browser here has one |

**Is the WebGPU bundle worth its time now? No: it belongs at the end of M6, as its last item.** (a) Other devices open the game over http, where `navigator.gpu` does not exist: only this laptop itself (`localhost`) could use it until K11 (`movement-and-shipping.md`) brings https, and K11 is worth its time only together with G1. (b) Where it would start, the
WebGL2 bundle already runs at its best step; it would add TAA, cascades, contact shadows and volumetric fog, but not SSAO (4 storage textures). (c) It doubles the building (8 to 10 minutes each time, *measured*) and the browser tests. (d) Nothing is lost by waiting: the shaders
are the same ones that the desktop program proves. If M6 is late, the game ships without it, and the notes say so.

## 6. Items

Four lanes that never share a file. Checks of every item: `clippy` and `cargo test` of its crates, and pictures before and after with `cargo run -p ts_render --example light -- <name>` (no screen needed) or `view`, looked at in full size.
`cargo run -p ts_render --example light -- cost` prints the chip's time per part on the desktop (indicative); R1 begins with it.
The integrator runs `cargo xtask bench` three times only: after wave 1, after wave 4, at the end. **If `swing` or `fight` falls below reach 0.77 or 55 pictures a second, the last thing that costs time is turned down in its data file.**

| Id | Title | Owns | Min | Needs |
|---|---|---|---|---|
| C1 | Contracts of §7 | `crates/core`, `crates/contracts`, `bins/thespade/examples/view.rs`, a few lines in `crates/world`, `crates/ui`, `assets/i18n` | 45 | |
| R1 | Near things first; coats get their own file | `crates/render`, `crates/quality`, `graphics.ron` | 50 | |
| R2 | Contrast, dark haze, glow | same without `coat.rs` | 60 | R1 |
| R3 | T2 and T3 on the camera | same without `coat.rs` | 60 | C1, M6, R2 |
| M1 | Simpler far surfaces | `crates/materials` | 45 | C1 |
| M2 | Ground near the eye, wetness | `crates/materials`, `surfaces.ron`, `crates/quality/src/coat.rs` | 55 | R1, M1 |
| M4 | Heroes in the light of the forest | same | 60 | M2 |
| M3 | Leaves and wind | same | 50 | M4 |
| M5 | Water | same and `crates/flora` | 60 | C1, F4, M3 |
| L1 | Effects light the ground, splash | `crates/materials`, `crates/combat/src/effects` | 45 | C1, M5 |
| M6 | Prepass, cascades, occlusion in the forest shader | `crates/materials` | 60 | L1 |
| F1 | Leaf cards cut to their leaves | `crates/flora`, `tools/surfaces` | 45 | |
| F2 | Crowns and plants with depth | `crates/flora`, blocks `looks`, `habits` | 60 | F1 |
| F3 | Litter, roots, bark | `crates/flora` | 60 | F2, M2 |
| F4 | Grab vines and lianas | `crates/flora` | 45 | F3 |
| H1 | Folds, skin, hair in the pictures | `spikes/s7-character/tools`, `assets/characters` | 60 | |
| H2 | Hair that moves | same and `crates/animation` | 45 | H1 |
| G1 | WebGPU bundle, last item of M6 | `xtask`, `web`, `e2e` | 60 | R3, K9, K10 |

R1 first moves the block `coats` of `graphics.ron` to a new `assets/data/surfaces.ron` and the struct `Coat` to `crates/quality/src/coat.rs`; `graphics().coats` stays, so no caller changes. From then on these two files belong to lane M.

| Wave (about an hour) | R | M | F | H |
|---|---|---|---|---|
| 1 (C1 at its start) | R1 | M1 | F1 | H1 |
| 2 | R2 | M2 | F2 | H2 |
| 3 | | M4 | F3 | |
| 4 | | M3 | F4 | |
| 5, 6, 7 | | M5, L1, M6 | (M5 uses `crates/flora`) | |
| 8 | R3 | | | |

| Item | What the player notices | The test that finds real faults |
|---|---|---|
| R1 | In swings and fights the forest reaches farther, the light shafts stay | Unit test on a made-up list: rings in order, every key kept once. Bench: chip time or reach better than §1 |
| F1 | The same picture, more reach | Every corner of a cut card lies inside the old card; the tool finds no leaf pixel outside; 600 000 triangles hold |
| M1 | Nothing, except more reach | Pictures at 0.95 and 1.05 of the distance of the change differ by less than 3 % |
| R2 | Real dark, warm light, bright gaps glow | `light` prints the brightness of the darkest 5 %, the middle and the brightest 2 % of five views: darkest at most 0.05, brightest at least 0.85 |
| F2 | Crowns with depth, plants that stand on the ground | Inside of a crown at most 0.6 as bright as outside; ground below a group darker than beside it; at most 3 % more triangles |
| M2 | Single leaves on the ground, wet shores | `cost`: ground at most 0.4 ms dearer; the existing test that forbids slow words in the pixel part |
| F3 | Leaves and twigs on the ground, trunks with roots | For every tree of the game: the lowest ring is below the ground on all sides. 600 000 triangles hold |
| M3 | Gusts run through the forest | Shader and shadow use the same `sway`; the foot of a card moves 0, no tip more than 17 cm |
| M4 | The hero walks through spots of light, cloth looks like cloth | `Stage`: no mesh below a `Figure` keeps `StandardMaterial`; the hero in a gap is at least 1.6 times as bright as in the shade |
| F4 | Vines that look grown | The wreath stays 0.6 to 1.0 m above the end; not more triangles than today |
| M5 | Water with shores, current and reflections | Pure test: no edge of the water above the ground around it, depth 0 at every shore. Pictures from 1, 5 and 30 m |
| L1 | Runes, seeds and fire light the ground | With more than eight lights the strongest near ones win; nothing is allocated per frame |
| M6, R3 | On a strong computer steady leaves, soft dark corners, many shadows | `view ... fine` and `full` without an error of the renderer, also with `WGPU_SETTINGS_PRIO=webgpu`; `Refinement::fitting` for WebGL2, 4 and 5 storage textures; eight pictures in a row of a swing without ghosts |
| H1, H2 | Folds, skin, moving braids | `npm --prefix spikes/s7-character/tools test`; files not larger than 1.6 MB; hair stays within 0.25 m of the head in a fast turn |
| G1 | A strong computer gets T2 in the browser: on `localhost` at once, on other devices with K11 | Chrome with the switches above on `localhost`: title, one minute of play, no error; without them the page picks `gl` |

Loading: about four more shader programs (far, water, two for the glow) of about 0.15 s each, so about 13 s with an empty cache instead of 12.4 s (*measured*), and 1.4 MB more pictures. Saved games are not touched; only the settings get the new word `ultra`.

## 7. Changes for the integrator (C1)

| Where | Change | Who writes | Who reads |
|---|---|---|---|
| `crates/core/src/progress.rs`, `Quality` | add `Ultra = "ultra"` as the last one. Old settings load as before; one more case in `crates/save/tests/versions.rs` | `ts_ui` | `ts_render::pace`, `ts_quality::Director` |
| `crates/contracts/src/realm.rs`, `Surface` | add `Water`; comment: on solid surfaces the alpha of the vertex colours is 255 for dry and 0 for wet | `ts_world` | `ts_materials` |
| `crates/contracts/src/realm.rs` | `#[derive(Component)] pub struct Coarse;` on meshes of the two coarser levels | `ts_world` (`stream`) | `ts_materials` |
| `crates/contracts/src/realm.rs` | `#[derive(Resource)] pub struct Offers { pub ultra: bool }`, false by default | `ts_render` at the start | `ts_ui`, `options.rs`: leaves *Ultra* out of the list |
| `crates/contracts/src/show.rs` | `#[derive(Message)] pub struct Shine { pub at: Vec3, pub color: Vec3, pub radius: f32 }`: a light for this frame, colour in linear light | `ts_combat`, `ts_story` | `ts_materials` |
| `crates/contracts/src/show.rs`, `Effect` | add `Splash`; `toward` is the speed | `ts_player`, `ts_enemies` | `ts_combat` |
| `bins/thespade/examples/view.rs` | third argument `plain`, `fine`, `full`; inserts `ts_render::Forced` in `Stage::new` (with R3) | | |
| `crates/world/src/lib.rs`, `surface_of` | `Layer::Water => Surface::Water` (with M5) | | |
| `assets/i18n/it/gioco.ftl`, `ui.ftl` | `qualita-ultra = Ultra`; `opzione-qualita-riavvio = Gli effetti cambiano al prossimo avvio del gioco.` | | `ts_ui` |

## 8. The three largest risks, and the way out that is taken without asking

1. **The chip stays full**, because R1 and F1 win less than hoped. Way out, in this order, each one number in a data file: `glow.strength: 0`, `anisotropy` of the ground back to 2, half of the litter. F2, F4, H1, H2, grading and wind cost next to nothing and stay.
2. **TAA leaves ghosts or holes in leaves and swinging vines** (their meshes are written anew in every frame, so they have no old place). Way out: `fine` keeps FXAA, one word in `refinements`, and T2 is occlusion, contact shadows and cascades.
3. **The new world changes `crates/flora` and `world.ron` at the same time**, and lane M is long (seven items). Way out: F1 to F4 go first and touch only how things look (`geometry.rs`, `plants.rs`, `vine.rs`, `tree/wood.rs`, colours in `draw.rs`); if the world is faster, they wait for its commit. M1, M6 and R3 are dropped before anything of the browser's picture.

## 9. Needed from the other designs

- **World:** rivers and lakes as data with level, depth and direction of the current at a place (`Land`), at most 1 m deep where one walks; nobody else in `crates/flora` during waves 1 to 5, or a fixed hour for it; `looks` and `habits` move to `assets/data/flora.ron`, if the world needs `world.ron` at the same time.
- **Movement and shipping:** in `crates/animation` the order is A4, H2, K6, K7; the camera stays 0.25 m above water; whoever walks through water sends `Effect::Splash`. G1 comes after K9 and K10, which own `web` and `xtask` before it; K11 comes after G1.
- **Enemies, adventure:** glowing things send `Shine`; new figures keep the mesh names `flesh`, `cloth`, `kit`; nobody else in `crates/combat/src/effects` while L1 runs.
- **Integrator:** C1, A0, E1 and K0 change the same crates: one builder does them one after the other, first of all.

## 10. Left out, and why

- Two or more cascades, TAA, SSAO on WebGL2: the engine cannot (S1).
- Real reflections of trunks and people, clear water with refraction, swimming under water: each needs the scene drawn again or copied, 2 to 5 ms.
- A depth prepass in the browser: it would double the draw calls, and the main thread is full. R1 brings most of it for nothing.
- Hair of single strands, cloth simulation, wet clothes, traces in the mud, day and night: much work for things seen for a second.
- New photographs: 8 pictures are enough, and the memory while loading already reaches 1.45 GB for a moment (*measured*).
- A shader of their own for enemies: they have painted surfaces, and the forest's light reaches them through `around.rs`.
