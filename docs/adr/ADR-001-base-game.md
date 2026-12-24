# ADR-001: technical decisions for the base game

- **Date:** 2026-12-23. **Status:** accepted. It replaces ADR-001 to ADR-007 of plan §9 (plan §0.6).
- **Evidence:** the reports of the experiments in `spikes/*/REPORT.md`, measured on the development laptop (Core i7-10610U, Intel UHD
  graphics) while other programs ran, so all timings are indicative. The exit criteria of the base game measure again.

| # | Decision | Why | Evidence |
|---|---|---|---|
| 1 | Bevy 0.20.1, pinned. *Go* | Starts and draws in Chrome, Brave and Firefox on WebGL2 and natively | S1 |
| 2 | One web bundle for WebGL2 in the base game. The page can already choose a WebGPU bundle; it comes with M2 | No browser on this laptop has a WebGPU adapter, and WebGL2 runs everywhere | S1 |
| 3 | The forest uses lean shaders of our own. Only heroes and enemies use the engine's standard material | Lean holds 60 fps at every resolution in Chrome, standard reaches 21 to 36 fps | S2 |
| 4 | On WebGL2 only: one shadow cascade, FXAA or SMAA, bloom, distance fog. Never request TAA, volumetric fog, contact shadows or the atmosphere there | They stop the renderer; SSAO is ignored | S1 |
| 5 | Render scale by `MainPassResolutionOverride` and a stretch pass of our own. FXAA before the stretch, bloom after it, no effect that reads the depth buffer below 100 % | 0.5 to 1.7 ms less on the main thread than drawing into a smaller image; a new scale is one number | S2 |
| 6 | At most 250 draw calls for the forest with its shadows (was 400) and 3 ms of simulation (was 4) in the browser. Heroes, enemies, effects and the interface come on top, up to 60 more | The engine alone takes 5 to 6 ms of the main thread, each draw call 6 to 9 µs more. With 164 to 307 calls in all, Chrome shows 58.3 pictures a second at full screen, 99 % of them within 20.7 ms (24 December 2026) | S2, test `from_everywhere_the_forest_is_cheap_enough`, `cargo xtask bench` |
| 7 | Meshes of the forest keep their copy in main memory (`RenderAssetUsages::default()`) | Without it WebGL2 needs twice the time on the main thread | S2 |
| 8 | Collision: shapes of `parry3d`, sweep and controller of our own in `ts_collision`, no physics engine. `enhanced-determinism` stays off, native builds never enable `fma` | 0.04 ms per step for a hero, ten enemies and the camera; the same result bit for bit in the browser and natively | S9 |
| 9 | Input: listeners of our own on the page. A press waits in a queue and reaches exactly one step of the simulation | The engine's own path loses or doubles presses and lets Tab, wheel and pinch act on the page | S3 |
| 10 | Interface drawn by the engine, always at full resolution, in Cantarell (OFL) | Same pixels at every render scale, all Italian letters | S2 |
| 11 | Characters: rigged bodies, hair and 43 animations by Quaternius (CC0). Clothes are made from the body by a tool | Licence verified at the source | `assets/LICENSES.md` |
| 12 | Sound is synthesised by our own code | Nothing to license, nothing to download | – |
| 13 | WebAssembly with SIMD | Every browser since 2023 has it; it sets the oldest Safari to 16.4 | `.cargo/config.toml` |
| 14 | Windows programs are cross-built with mingw, macOS is type-checked. Both use the build folder `target/cross` | In the shared folder a build for another system blocks every other build | tried on 2026-12-23 |
| 15 | Bark, ground, stone, mud, planks, metal and all leaves are photographs of Poly Haven (CC0), prepared by `tools/surfaces`. The game makes the smaller versions and the slopes of the relief while it loads | Painted patterns never looked real. The engine makes smaller versions with compute shaders, which WebGL2 does not have | pictures of 2026-12-24, `assets/LICENSES.md` |
| 16 | `config/thespade.toml` holds the server (`bind`, `port`), the storage (`backend`, `folder`) and the first values of the options (`settings`). All numbers of the game itself stay in `assets/data` | One place for each value. The other entries of plan §6.7 come with the features that need them | `config/thespade.example.toml` |
| 17 | Difficulty of plan §5.6 with measured numbers in `assets/data/rules.ron`. Medio: groups of 2 to 4, life ×1.15, pauses ×0.85. Difficile: blows ×1.3 (was 1.5). New in every difficulty: how many attack at once (1, 2, 3), the pause between two attacks (1.2, 0.5, 0.4 s), how well enemies aim ahead (50, 85, 100 %) and how much they grow with the hero (5, 7, 7 % a level) | With the first numbers a practised player won every fight on Medio, and later one weapon in two decided more than the difficulty. Now a practised player wins 100, 93 and 54 % of the ambushes, on Difficile 46 to 70 % with each of the eight weapons, and a beginner wins all of them on Facile. A shock of the glove or the lightning only delays a blow, it does not cancel it any more, and on Facile one troll guards the first seed instead of two (`encounters.ron`) | `crates/ai/tests/balance.rs`: whole fights with every weapon at three levels |
| 18 | The web program may have 17 MB packed (was 15) | Measured: 16.4 MB packed, 63.4 MB unpacked, about 12.8 MB of it code. The title is there after 13.7 s at the first start and 6.1 s at the second, of 20 and 8 allowed. Thin linking makes it larger (18 MB). M6 looks for what can go. In the packages, without test commands: 16.3 MB packed, 63.2 MB unpacked | `artifacts/B/round-2/speed`, 24 December 2026 |
| 19 | The desktop program draws the same number of pixels as the browser on this laptop. 60 fps at 900 lines (plan §6.9) moves to M6 | Measured at full screen: 56.7 fps in all, 58 to 60 after the first 13 seconds, at 1280×720 to 1504×846 | `artifacts/B/round-2/speed`, 24 December 2026 |

**Not verified:** a real trackpad (`node spikes/s3-input/manual.mjs`, two minutes), Safari, Windows and macOS themselves, other graphics
chips, battery power, more than 15 seconds of heat.
