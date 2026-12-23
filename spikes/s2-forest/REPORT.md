# Spike S2: forest stress, lean shader, render scale, native interface

> **State.** The experiment was ended on 2026-12-23 at 23:24, when the owner chose the base game (plan §0). All results
> below are complete, from the calm runs in `artifacts/M0/s2-forest/bench.json`. Not done: one more confirmation run of the whole matrix with
> the final script, and the independent review.

Evidence for ADR-001 (budgets), ADR-003 (render scale) and ADR-007 (interface). Measured on 2026-12-23 on the
development laptop while other agents worked, so **every timing here is indicative**; the evidence runner repeats them
alone. The numbers come from `artifacts/M0/s2-forest/bench.json` unless the text says otherwise.

## Question

With a representative forest (about 600 k visible triangles, 400 draw calls, two foliage layers, one shadow cascade),
what are the frame times on this laptop in Chrome on WebGL2 and natively, with the engine's standard material (`stock`)
and with a material of our own (`lean`)? Does a lower render scale work while the interface stays at native resolution?

## Answer

- **Go, with step 1 of the R1 ladder: lean forest shaders instead of stock PBR.** Step 2, a lower floor, is not needed.
- **The lean look holds the budgets of plan 6.9 at every scale, 100 % included.** Chrome at 1286x724: 60 fps, p95 16.9
  ms, p99 17.1 ms. Native at 1600x900: 60 fps, p99 17.3 ms.
- **The stock look misses them at every scale.** Chrome at 1286x724: 35.6 fps. Native at 1600x900: 23.2 fps.
- **Stock is limited by the GPU, on both targets. So is lean natively. Lean in Chrome uses both sides about equally:**
  9.9 ms of GPU time and 8.2 ms of main thread per frame at 1286x724.
- **For the game the main thread in Chrome is the tighter side.** The engine alone takes 8.2 of the 10 ms with about 400
  draw calls. The GPU has about 5 ms left at 60 fps, with FXAA on, for heroes, enemies, water and light.
- **A lower render scale works, with both scalers.** Use `override`: the main pass draws into a part of the full-size
  target, and a pass of our own stretches it. It takes less main-thread time, and a new scale is one number.
- **The interface approach holds.** The panel and its text, drawn by the engine, are the same pixel for pixel at scale
  0.67 and 1.0, on both targets, and the font has all Italian letters.

## Against the budgets

Budgets: Chrome average at least 55 fps, p95 at most 22 ms, p99 at most 33 ms, no frame over 100 ms, main thread at most
10 ms; native average at least 60 fps at 900p or more. Full screen, 1920x1080 physical pixels, v-sync on, 15 s per run
after 4 s of warm-up, no FXAA and no bloom. "Other cores" is what programs outside this benchmark kept busy meanwhile.

| Look | Internal | fps | p95 ms | p99 ms | Longest ms | Main thread ms | Budgets | Other cores |
|---|---:|---:|---:|---:|---:|---:|---|---:|
| Chrome, stock | 1920x1080 | 21.1 | 51.2 | 51.8 | 53 | 9.8 | misses average, p95, p99 | 0.1 |
| Chrome, stock | 1536x864 | 28.0 | 37.5 | 38.0 | 39 | 9.9 | misses average, p95, p99 | 0.1 |
| Chrome, stock | 1286x724 | 35.6 | 29.8 | 30.4 | 32 | 9.2 | misses average, p95 | 0.0 |
| Chrome, lean | 1920x1080 | 60 | 17.3 | 17.9 | 20 | 8.8 | holds | 0.1 |
| Chrome, lean | 1536x864 | 60 | 16.8 | 17.0 | 20 | 8.5 | holds | 0.1 |
| Chrome, lean | 1286x724 | 60 | 16.9 | 17.1 | 18 | 8.2 | holds | 0.1 |
| Native, stock | 1920x1080 | 18.9 | 66.9 | 67.7 | 68 | 1.2 | misses average | 0.1 |
| Native, stock | 1600x900 | 23.2 | 51.0 | 51.3 | 52 | 1.1 | misses average | 0.1 |
| Native, stock | 1536x864 | 24.3 | 51.1 | 51.5 | 53 | 1.1 | misses average | 0.0 |
| Native, stock | 1286x724 | 30.1 | 34.6 | 50.8 | 52 | 1.0 | misses average | 0.2 |
| Native, lean | 1920x1080 | 60 | 17.0 | 17.2 | 18 | 1.0 | holds | 0.1 |
| Native, lean | 1600x900 | 60 | 17.1 | 17.3 | 18 | 1.1 | holds | 0.1 |
| Native, lean | 1536x864 | 60 | 17.0 | 17.2 | 18 | 1.1 | holds | 0.1 |
| Native, lean | 1286x724 | 60 | 17.0 | 17.4 | 19 | 1.0 | holds | 0.2 |

- The main thread does everything in the browser. Natively another thread renders, so the column shows the main schedule
  only.
- At the pace of a 60 Hz screen, one lost refresh in a hundred still counts as 60 fps.
- With the FXAA of tier T0, lean at 1286x724 in Chrome: 60 fps, p99 17.7 ms, main thread 8.5 ms.
- **Other programs hurt.** In earlier disturbed runs of this look in Chrome, with 4 of 8 threads taken, the frame rate
  stayed at 59 to 60 fps while the main thread needed 13 to 15 ms. With 5 to 6 taken it fell to 48 and 54 fps. Calmer
  repeats replaced these runs in bench.json.

## CPU or GPU

The same runs without a frame limit and with GPU timers. Where the GPU time is close to the frame time, the GPU sets the
pace; the main thread then contains waiting for it.

| Look | Internal | Frame ms | GPU ms | Main thread ms | Other cores | GPU MHz |
|---|---:|---:|---:|---:|---:|---:|
| Chrome, stock | 1920x1080 | 53.7 | 43.5 | 53.5 | 0.0 | 915 |
| Chrome, stock | 1536x864 | 38.5 | 34.2 | 38.2 | 0.2 | 866 |
| Chrome, stock | 1286x724 | 31.0 | 28.0 | 30.7 | 0.1 | 848 |
| Chrome, lean | 1920x1080 | 12.3 | 11.8 | 11.9 | 0.1 | 827 |
| Chrome, lean | 1536x864 | 11.5 | 11.0 | 11.0 | 0.1 | 856 |
| Chrome, lean | 1286x724 | 10.3 | 9.9 | 9.9 | 0.1 | 880 |
| Native, stock | 1920x1080 | 54.5 | 54.1 | 1.3 | 0.0 | 1059 |
| Native, stock | 1600x900 | 42.7 | 40.8 | 1.2 | 0.0 | 1076 |
| Native, stock | 1536x864 | 41.1 | 39.7 | 1.2 | 0.0 | 1074 |
| Native, stock | 1286x724 | 33.0 | 30.2 | 1.1 | 0.0 | 1073 |
| Native, lean | 1920x1080 | 11.5 | 10.2 | 1.6 | 0.4 | 991 |
| Native, lean | 1600x900 | 10.6 | 9.1 | 1.4 | 0.1 | 1005 |
| Native, lean | 1536x864 | 10.9 | 9.3 | 1.4 | 0.3 | 941 |
| Native, lean | 1286x724 | 9.9 | 7.9 | 1.4 | 0.1 | 974 |

**The uncapped numbers react to the resolution**, so they are usable. From 1920x1080 to 1286x724 a frame of `stock` gets
23 ms shorter in Chrome and 22 ms natively, a frame of `lean` 2.0 and 1.5 ms. The GPU timers agree: the main pass of
`lean` in Chrome falls from 7.6 to 5.1 ms. Two limits:

- Percentiles of uncapped runs in Chrome mean nothing, because frames queue up in front of the GPU.
- Runs of `lean` scatter, because without a frame limit the processor sits at its heat limit (97 to 98 °C) and changes
  its clocks. An earlier calm set of the same runs (not in bench.json) differs by up to 1.3 ms in the frame time, 0.8 ms
  in the GPU total and 0.3 ms in single passes. Smaller differences than these mean nothing.

**The difference between the looks sits in the main pass:** 23.9 ms against 5.1 ms at 1286x724 in Chrome. The shadow
filter is not the reason: with the single sample of `lean` instead of the engine's nine, `stock` still takes 26.0 ms of
GPU time instead of 28.0.

**Fewer pixels are a weak lever for the lean look.** Going from 100 to 67 % saves 1.9 ms of GPU time in Chrome and 2.2
ms natively. Vertices, shadow casters and draw calls cost the same at every scale. More speed has to come from fewer
draws and less foliage.

**CPU and GPU share heat and power.** With 4 of 8 threads taken by other programs the GPU clock fell from about 850 to
700 MHz, and an uncapped frame of `lean` at 1286x724 took 15.9 instead of 10.4 ms (disturbed run, replaced in
bench.json). At a steady 60 fps the processor was at 90 °C in Chrome and 83 °C natively after a few seconds. Work that
the game adds on the CPU slows the GPU as well.

## What the effects cost

Lean look in Chrome at 1286x724, scaler `override`, uncapped, GPU time in ms:

| Run | All | Shadow pass | Main pass | Passes after it | Frame |
|---|---:|---:|---:|---:|---:|
| shadow, no FXAA, no bloom | 9.9 | 2.0 | 5.1 | 2.7 | 10.3 |
| no shadow | 9.1 |  | 5.5 | 2.9 | 10.2 |
| with FXAA | 11.7 | 1.9 | 4.9 | 4.8 | 12.4 |
| with bloom | 13.9 | 1.9 | 4.4 | 7.5 | 15.2 |

- **Shadow, one cascade: 2.0 ms**, the time of its own pass, and about 60 of the draw calls. The totals say less than
  the pass, because they scatter more.
- **FXAA: 2.1 ms**, seen in the passes after the main pass.
- **Bloom: about 4 ms** at full resolution, HDR targets included.

One cascade and FXAA, as the plan has them for T0, are affordable. Bloom on top would leave about 1 ms at 60 fps, so it
belongs in T1 as planned.

## The main thread in Chrome

At the pace of the screen, with fewer and fewer meshes in the same forest:

| Meshes | Draw calls | Main thread ms | p95 ms | Earlier calm run ms (not in bench.json) |
|---|---:|---:|---:|---:|
| all | 410 | 8.2 | 10.0 | 8.7 |
| half | 227 | 6.0 | 7.3 | 6.4 |
| none, interface only | 4 | 5.8 | 7.4 | 4.9 |

So the engine takes **5 to 6 ms per frame for itself, and 6 to 9 µs per draw call**. The plan allows 10 ms for the whole
frame, 4 ms of it for the simulation. With 400 draw calls that does not add up.

## Which scaler

| | `override` | `image` |
|---|---|---|
| How | `MainPassResolutionOverride` on the camera and a stretch pass of our own | the 3D camera draws into a smaller image, a second camera shows it as the lowest interface node |
| Main thread at 60 fps | 8.2 ms | 9.4 ms |
| The same with FXAA | 8.5 ms | 9.4 ms |
| The same with a new scale twice a second | 8.4 ms, p99 of the frames 16.9 ms | 9.6 ms, p99 of the frames 17.0 ms |
| GPU: plain, FXAA, bloom | 9.9, 11.7, 13.9 ms | 11.2, 11.7, 13.1 ms |
| Native frame, uncapped | 9.9 ms | 10.0 ms |
| A new scale means | one number | a new image, new targets, a new depth buffer |
| Screen positions (`world_to_viewport`) | in window pixels | in pixels of the small image, to be converted |
| Effects that read the depth buffer | not usable below 100 % | usable |
| Code | about 170 lines with a render pass, to be checked at every engine upgrade | standard components only |

**Use `override`** for T0 and T1, the tiers that run below 100 %. In every pair of runs, also in the earlier calm set,
it took 0.5 to 1.7 ms less main-thread time. The pictures are alike; they differ by shifts of less than a pixel. Three
rules come with it:

1. **FXAA before the stretch.** After it, FXAA changed 1.8 % of the pixels instead of 7.0 % (native screenshots, not in
   bench.json).
2. **Bloom after the stretch**, because it needs a filled target.
3. **No effects that read the depth buffer below 100 %.** Volumetric fog, SSR, SSAO, depth of field, motion blur, TAA
   and SMAA do not mention `MainPassResolutionOverride` in the pinned sources. The plan has them only in T2 and T3,
   which run at 100 %. If those tiers should ever scale, take `image`.

## The interface

`interface-proof.mjs` stops the camera and takes the same moment at scale 1.0 and at 0.67 with both scalers. It passed;
`interface/interface.json` and the screenshots are next to bench.json.

| Scale 0.67 against 1.0 | Largest channel difference in the panel | In the 3D scene | Scene pixels changed |
|---|---:|---:|---:|
| Chrome, `override` | 0 | 99 | 31 % |
| Chrome, `image` | 0 | 96 | 31 % |
| Native, `override` | 0 | 102 | 31 % |
| Native, `image` | 0 | 100 | 31 % |

- `src/sample.txt` has 142 different characters, among them the accented vowels in both cases and « » ’ – … € °. All are
  in the character map of `assets/fonts/Cantarell-Regular.otf`; the script reads the font file.
- The interface pass takes 0.2 ms of GPU time natively.
- **Do not compare Chrome screenshots with native ones.** Chrome converts colours for the screen: the panel is (18, 26,
  20) natively and (25, 32, 27) in Chrome. Within one target the comparison is exact.

## Engine findings for the forest

1. **Chunk meshes on WebGL2 need `RenderAssetUsages::default()`, not `RENDER_WORLD`.** With `RENDER_WORLD`, which is
   meant to save memory, the main thread took 20.8 instead of 9.9 ms (uncapped, 1175 loaded meshes). Only such meshes
   get bounds stored in a metadata buffer (`Mesh::take_gpu_data`). Without storage buffers each gets a buffer of its own
   (`bevy_render/src/mesh/allocator.rs:439`), and `prepare_mesh_bind_groups_for_phase`
   (`bevy_pbr/src/render/mesh.rs:4107`) builds three bind groups per buffer in every frame, visible or not. The price of
   the copy here: 431 instead of 327 MB of WebAssembly memory.
2. **Shadow casters write `frag_depth` in the browser**, which rules out early depth tests. The shadow pass takes 2.0 ms
   there and 1.0 ms natively. The WebGL backend looks for `GL_EXT_depth_clamp` (`wgpu-hal/src/gles/adapter.rs:500`), but
   browsers leave out the `GL_`, so the engine always emulates the feature.
3. **Opaque meshes are drawn by asset id, not from near to far** (`Opaque3dBinKey`). For the lean look it hardly
   matters: 10.1 ms of GPU time when near meshes happen to come first, 9.9 ms in random order.
4. **An `Image` as render target needs `copy_on_resize = false`.** Otherwise its first resize stops the renderer in
   Chrome.
5. **Mipmaps have to be built in code**, because the engine's generator is a compute shader. `src/textures.rs` does it
   and keeps the coverage of the leaves in every level, so that foliage does not thin out with the distance.
6. **At 110 % desktop scale Chrome makes a full-screen page 1081 device pixels high.** `web/main.js` limits the canvas
   to the screen.

## How to repeat it

From the repository root, with `cargo` on the PATH. The scripts take `target/browser.lock` for each run by themselves.

```sh
node spikes/s2-forest/bench.mjs --out artifacts/M0/s2-forest            # builds, then the whole matrix
node spikes/s2-forest/bench.mjs --quick --out artifacts/M0/s2-forest    # one Chrome run and one native run
node spikes/s2-forest/bench.mjs --no-build --noisy 0.5 --calm 60        # repeats runs that other programs disturbed
node spikes/s2-forest/bench.mjs --table                                 # shows bench.json
node spikes/s2-forest/interface-proof.mjs                               # the interface proof with its screenshots
node --test "spikes/s2-forest/tests/*.test.mjs"                         # tests of the scripts
```

The whole matrix took 24.4 minutes (53 runs, exit code 0; the run with `filter=hw` was added later) while other programs
kept about half of the threads busy. `--quick` took 71 s. Both times are without compiling: after a change in `src/` the
release build adds 7 to 8 minutes. For the evidence runner: `--repeat 3` makes three rounds and keeps medians with their
range, `--max-load 0.5` repeats runs that other programs disturbed.

One run by hand, in Chrome and natively. `src/config.rs` explains all switches; they are the same in the address and as
arguments:

```sh
flock target/browser.lock node e2e/tools/run-page.mjs --serve dist/spikes/s2-forest --path '/?look=lean&scale=0.67&bench=15' \
  --fullscreen --timeout 60000 --wait 'window.__thespade?.benchResult' --eval 'window.__thespade.benchResult'
flock target/browser.lock target/release/spike-s2-forest --look=lean --scale=0.67 --bench=15 --out=result.json --exit
```

**For S6:** `dist/spikes/s2-forest/` is a complete site. The page sets `window.__thespade` with `ready`, `state()`,
`benchResult` and `command(json)`, which changes `scale`, `freeze` and `sweep` while the page runs.

**For S7:** `web/recorder.js` knows nothing about this spike. Load it as a classic script before the bundle and call
`frameRecorder.start()` and `stop()`. `start({ count: true })` counts draw calls and triangles per pass, which costs
time, so give it a run of its own. `start({ gpu: true })` adds GPU time per pass.

## The scene

One seed gives one forest. A test checks that, and both targets report the same hash (`5c420fb5a9e5463b`).

- 1175 loaded meshes with 2.8 million vertices: terrain, trunks with buttresses and branches, hanging vines, and two
  layers of alpha-tested foliage (canopy and undergrowth), in cells of 13.6 m up to 120 m away, with three levels of
  detail.
- One sun, one cascade of 2048x2048 over 36 m, fog by height and distance, procedural textures with mipmaps.
- `lean` has one light, simple ambient light, baked occlusion in vertex colours, light through leaves and alpha cut-out.
- Along the camera path a frame has 393 to 425 draw calls and 554 k to 603 k triangles, shadow pass included, with 1
  shadow pass and 2 foliage layers active (counted in Chrome).

## Not verified

- **The laptop to itself.** See the conditions.
- **The rest of the game:** animated characters (S7), water, particles, sound, game logic. They come on top of these
  numbers.
- **Loading chunks during play.** All meshes were loaded before the recording.
- **Heat over a longer time.** Runs lasted 10 to 15 s.
- **Battery power, other GPUs, WebGPU, Firefox and Brave.** S1 shows that the effects of T0 work in the last two.
- **Text input, scrolling and accessibility of the engine's interface.** The proof covers a panel with text.

## Recommendation

**ADR-001, budgets and go or no-go**

1. **Go with step 1 of the R1 ladder.** Keep the pinned engine and the frame-time budgets.
2. **Lower the limit for draw calls at T0 from 400 to 250, shadow pass included**, and the simulation from 4 to 3 ms.
   With 227 draw calls the engine takes about 6.0 ms, so the frame stays within 10 ms. Merging both foliage layers of a
   chunk, and its trunks with its vines, should get there. The alternative is 12 ms for the whole frame, with less
   reserve on a busy laptop.
3. **Keep 600 k visible triangles.**
4. **Make finding 1 a rule** for `ts_world` and `ts_materials`, with a bench that would notice a violation.

**ADR-003, render scale**

1. **`override` with its three rules**, for the tiers below 100 %. Keep 67 to 80 % for T0 and start at 80 %.
2. **The governor must know what limits the frame.** If it is the main thread, fewer pixels do not help. Then foliage
   density and view distance have to go down first; they save draw calls too.

**ADR-007, interface**

**The engine's own interface, at native resolution, above the scaled 3D image.** Sharpness and Italian text give no
reason for an HTML layer above the canvas.

## Conditions

- **Machine:** Intel Core i7-10610U CPU @ 1.80GHz, UHD Graphics (CML GT2), 15 GB, Mesa 26.0.7, Linux 7.0.10, KDE on
  Wayland, screen 1920x1080 at 60 Hz and 110 % desktop scale.
- **Chrome** 155.0.8059.39, new profile per run, WebGL2 on
  `ANGLE (Intel, Mesa Intel(R) UHD Graphics (CML GT2), OpenGL ES 3.2)`.
- **Native:** release build, Vulkan on `Intel(R) UHD Graphics (CML GT2)`.
- **Window:** full screen, 1920x1080 physical pixels in every run. Uncapped:
  `--disable-frame-rate-limit --disable-gpu-vsync` in Chrome, `PresentMode::AutoNoVsync` natively.
- **Power:** `/sys/class/power_supply/AC/online` was 1 in every run.
- **Other agents** were building and testing most of the time. Every run records how many CPU cores their programs used.
  The whole matrix ran from 20:34 to 20:58 local time with up to 6 foreign cores. Disturbed runs were then repeated
  until no run had more than half a core of foreign load. A result was only ever replaced because of the load, never
  because of its value.
