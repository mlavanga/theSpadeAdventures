# Spike S1: dual web build, bundle choice, effects per backend

Evidence for ADR-002. Measured on 2026-12-23 on the development laptop; conditions are at the end.

## Question

Do the `gl` and `gpu` bundles build and start, does `boot.js` pick the right one in Chrome, Firefox and Brave on this
laptop, and which effects of the tier table (plan §6.4) really exist on each backend?

## Answer

- **Both bundles build and start.** All three browsers get `gl` here, which is right: none of them has a WebGPU adapter
  without test switches. With a real adapter `boot.js` picks `gpu` by itself. A `gpu` bundle that does not come up
  ends on `gl` by itself.
- **WebGL2 has shadows with one cascade, FXAA, SMAA, bloom and distance fog.** TAA, volumetric fog and contact shadows are
  broken there, SSAO and the atmosphere are not available. Four of these five **stop the whole renderer** when they are
  requested; only SSAO is ignored quietly.
- **WebGPU in Chrome has everything except SSAO**, also with all effects of tier 3 at once, and its pictures match native Vulkan.
- **Native Vulkan has everything.**
- **Sizes fit with Brotli, and only just with gzip:** 8.3 MB and 13.9 to 14.0 MB per bundle, against a budget of 15 MB.

## How to reproduce

From the repository root, with `cargo` on the PATH. The scripts take `target/browser.lock` for each run by themselves.

```sh
cargo xtask build-web -p spike-s1-web --backend both --out dist/spikes/s1-web
node spikes/s1-web/verify.mjs --out artifacts/M0/s1-web            # all browser checks: verify.json, verify/*.png
node spikes/s1-web/matrix.mjs --out artifacts/M0/s1-web/matrix     # effect x backend: matrix.json, <backend>/<configuration>.png

cargo xtask build-web -p spike-s1-web --backend both --opt --out dist/spikes/s1-web/opt
node spikes/s1-web/measure.mjs --out artifacts/M0/s1-web           # sizes.json, times.json
```

`verify.mjs --only <text>` runs the cases whose name contains the text, `--list` names them. `matrix.mjs --only taa,tier-2
--targets webgl2` runs a part of the matrix, `matrix.mjs --judge` repeats the verdicts from the saved runs. One effect by hand:
open `/?backend=gl&fx=shadows:2,bloom`, or run `target/debug/spike-s1-web --fx shadows:2,bloom`. The effects are listed in
`src/effects.rs`.

## Bundle choice

`verify.mjs` runs 20 cases; all pass. A case that starts a bundle also checks that the page threw no error (except where a crash is
the point), that at least 60 frames were drawn, that canvas and engine have CSS size times device pixel ratio within 1 px, and that the
screenshot shows the scene.

| Case | Bundle | Reason given by `boot.js` | Canvas |
|---|---|---|---|
| Chrome 155, window / full screen | `gl` | `no-adapter` | 1372x651 / 1920x1081 |
| Brave 155, window / full screen | `gl` | `no-adapter` | 1372x657 / 1920x1081 |
| Firefox 151, window / full screen | `gl` | `no-webgpu` (no `navigator.gpu`) | 1395x691 / 1920x1080 |
| Chrome, `?backend=gl`, although a real adapter exists | `gl` | `requested` | window |
| Chrome, `?backend=gpu` without an adapter | `gl` | `no-adapter` | window |
| Chrome, `http://spade.test` (an address on the network) | `gl` | `insecure-origin`, https hint visible | window |
| Chrome drawing with the processor (`--disable-gpu`) | `gl`, starts after a click on "Gioca comunque" | `no-adapter`, message about acceleration | window |
| The same on `http://spade.test` | `gl`, waits for the click (not clicked here) | `insecure-origin`, both messages, neither covers the other | |
| Chrome without WebGL2 (`--disable-gpu --disable-software-rasterizer`) | none | `no-webgl2`, message with the steps | |
| Chrome with a real WebGPU adapter (test switches) | **`gpu`** | `real-adapter` | window |
| Chrome with only a software WebGPU adapter (`--enable-unsafe-webgpu`) | `gl` | `software-adapter` | window |
| `gpu` bundle missing / throws / never ready / adapter vanishes | `gl` after a reload | `gpu-failed`, with the cause in the address | window |
| `gl` bundle throws | `gl`, fails | message "Il gioco non è partito" with the cause | |

The last two rows use a page that pretends to have an adapter or replaces a bundle (`tools/site.mjs`); everything else is the
browser's real behaviour. "Adapter vanishes" runs the real `gpu` bundle, whose engine then finds no adapter and panics.

Three things that the cases brought to light:

- **A stock Chrome 155 with graphics acceleration switched off has no WebGL2 at all.** It does not fall back to software
  rendering. Playwright hides this, because it passes `--enable-unsafe-swiftshader` by default (checked once with
  `ignoreDefaultArgs`). Such players therefore see the message about missing WebGL2 and not the one about slow software
  rendering, so both give the same steps to switch acceleration on.
- **Chrome offers Brotli only to secure origins.** For the same file it sends `accept-encoding: gzip, deflate, br, zstd` to
  `http://localhost` and only `gzip, deflate` to `http://spade.test`. Players on plain http download the gzip size.
- **Full screen in Chrome and Brave is one row higher than the screen.** At 110 % desktop scale the page is 982.73 CSS pixels high, which is
  1081 device pixels on a screen of 1080. Canvas and engine agree on 1081, so nothing is scaled. Firefox gives 1080.

## WebGPU for tests

`requestAdapter()` in Chrome 155 on this laptop, for every set of switches that was tried:

| Switches | Adapter |
|---|---|
| none | none |
| `--use-webgpu-adapter=swiftshader` | none |
| `--enable-unsafe-webgpu` | SwiftShader, marked as fallback (software) |
| `--enable-unsafe-webgpu --use-webgpu-adapter=swiftshader` | SwiftShader, marked as fallback (software) |
| `--enable-features=Vulkan` | Intel gen-9 (real) |
| `--ignore-gpu-blocklist` | Intel gen-9 (real) |
| `--enable-unsafe-webgpu --enable-features=Vulkan` | Intel gen-9 (real), **used by all scripts here** |
| `--enable-unsafe-webgpu --ignore-gpu-blocklist` | Intel gen-9 (real) |
| all three | Intel gen-9 (real) |

How to repeat one line of the table:

```sh
flock target/browser.lock node e2e/tools/run-page.mjs --serve dist/spikes/s1-web --path '/?backend=gl' \
  --flag=--enable-features=Vulkan --wait 'window.__thespade?.state().boot.choice' \
  --eval 'window.__thespade.state().boot.probe.webgpu'
```

The `gpu` bundle drew frames with these switches: state dump in `verify.json` (case `chrome-webgpu`), picture in
`verify/chrome-webgpu.png`. Players never need a switch: without an adapter they get `gl`.

## Effects per backend

`works` means that the renderer drew the effect, reported no error, and the picture differs from the same scene without it.
`not available` means that the engine refuses the effect and says so. `broken` means that it was accepted and failed.

| Effect | WebGL2 in Chrome | Native Vulkan | WebGPU in Chrome | What the engine says, or what decides it |
|---|---|---|---|---|
| Shadows, 1 cascade | works | works | works | |
| Shadows, 2, 3 or 4 cascades | **not available** | works | works | "The number of cascades configured for a directional light exceeds the supported limit of 1." See below |
| FXAA | works | works | works | |
| SMAA | works | works | works | |
| TAA | **broken** | works | works | `taa_pipeline`: "A image was used with multiple samplers" |
| Bloom | works | works | works | |
| Distance fog | works | works | works | |
| Volumetric fog | **broken** | works | works | `volumetric lighting pipeline`: "WGSL `textureLoad` from depth textures is not supported in GLSL" |
| SSAO | **not available** | works | **not available** | "ScreenSpaceAmbientOcclusionPlugin not loaded. GPU lacks support: Limits::max_storage_textures_per_shader_stage is less than 5." It is 0 on WebGL2 and 4 in Chrome on this GPU |
| Contact shadows | **broken** | works | works | `pbr_opaque_mesh_pipeline`: "WGSL `textureLoad` from depth textures is not supported in GLSL". No mesh is drawn any more |
| Atmosphere | **not available** | works | works | "AtmospherePlugin not loaded. GPU lacks support for compute shaders." Requested anyway, it stops the renderer: "Too many bindings of type StorageBuffers in Stage ShaderStages(FRAGMENT), limit is 0, count was 1" |

Pictures: `artifacts/M0/s1-web/matrix/<webgl2|native|webgpu>/<configuration>.png`. Compare each with `shadows.png`, and bloom and
the atmosphere with `hdr.png`, because they switch the camera to a floating-point target. All of them were also looked
at, the ones about anti-aliasing, contact shadows and SSAO enlarged.

- **More than one cascade on WebGL2 does harm.** The engine does not stretch the single cascade over the whole distance. It
  keeps the nearest one, so all shadows beyond its end disappear (here 10 m; compare `webgl2/shadows-2.png` with
  `webgl2/shadows.png`).
- **How far the pictures can be trusted.** The scene with shadows ran twice on every backend and gave identical pictures. TAA and
  contact shadows change a little from run to run. For every effect that both bundles draw, they agree within 6 steps of 255.
  Native Vulkan differs from both by 1.0 to 1.5 steps on average, also without any effect, so that shift comes from the browser.
  Beyond it, WebGPU differs visibly (by more than 8 steps) from native only with TAA (0.4 to 0.8 % of the pixels in two full
  runs), with contact shadows (0.02 to 0.04 %) and where SSAO is missing.
- **The stage of the matrix has a fixed size** (1364x638 device pixels). At 110 % desktop scale Chrome's window loses a pixel now and
  then, also with an empty page, and pictures of different size cannot be compared.

### The tiers of the plan as a whole

A shader stage has a limited number of textures (16 in both bundles), so each tier also ran with all its effects together:

| Tier of plan §6.4 | WebGL2 in Chrome | Native Vulkan | WebGPU in Chrome |
|---|---|---|---|
| T0: 1 cascade, FXAA, distance fog | works | works | works |
| T1 as written: 2 cascades, FXAA, distance fog, bloom | only 1 cascade, distant shadows missing | works | works |
| T1 with 1 cascade | works | works | works |
| T2: 3 cascades, TAA, bloom, distance and volumetric fog, contact shadows, SSAO | broken | works | works, without SSAO |
| T3: 4 cascades and everything of T2, atmosphere | broken | works | works, without SSAO |

`matrix.json` calls T1, T2 or T3 `not available` as soon as one of its effects is, hence for T1 on WebGL2 and for T2 and T3 on WebGPU.

### Limits that matter for our own shaders

| | WebGL2 | WebGPU in Chrome here | Native Vulkan here |
|---|---|---|---|
| Mesh batching (`GpuPreprocessingSupport`) | none, on the processor | preprocessing only | full, with culling |
| Sampled textures per shader stage | 16 | 16 | 102 |
| Storage textures per shader stage | 0 | 4 | 102 |
| Storage buffers per shader stage | 0 | 16 | 103 |
| Bind groups | 8 | 4 | 8 |

## Sizes

Budget (plan §6.9): 15 MB compressed per bundle, read as 15,000,000 bytes. Each number is the `.wasm` and the `.js` file together.

| Bundle | Raw | Optimised (`--opt`) | gzip 9 | Brotli 11 |
|---|---|---|---|---|
| `gl` | 146.1 MB | 54.8 MB | 13.9 MB (93 %) | 8.3 MB (55 %) |
| `gpu` | 146.1 MB | 55.2 MB | 14.0 MB (93 %) | 8.3 MB (55 %) |

This is the whole engine with almost no game code. Packing both bundles took 5 min 43 s here while others were working.

## Time to the first frame

Chrome, first visit (new profile), files from this machine and uncompressed, canvas 1372x651, median of three runs. The time
runs from the navigation to the first complete frame, with every shader compiled.

| Build | Probe done | Program started | First complete frame | All three runs |
|---|---|---|---|---|
| `gl` raw | 0.34 s | 1.32 s | 2.51 s | 2.49, 2.51, 8.82 s |
| `gl` optimised | 0.33 s | 1.04 s | 2.23 s | 2.22, 2.23, 2.34 s |
| `gpu` raw, with test switches | 0.16 s | 1.15 s | 2.05 s | 2.02, 2.05, 3.24 s |
| `gpu` optimised, with test switches | 0.16 s | 0.88 s | 1.78 s | 1.67, 1.78, 5.02 s |

These times are indicative. The slowest run of each row is from the first round, while other agents were compiling (load average 5 to
10); the other two rounds had a load average of 1 to 4. The game will add its own assets and shaders. Unpacking gzip or Brotli is
not part of the numbers.

## Recommendation for ADR-002

1. **Accept two bundles and the choice as built.** `gl` is the baseline. `gpu` starts only when `requestAdapter()` returns an
   adapter that is not a software fallback, and it falls back to `gl` with a reload.
2. **Give each tier a list of effects per backend.**
   - WebGL2 ends at T1, with exactly one cascade over the whole shadow distance.
   - WebGPU has all tiers, but not the engine's SSAO. The baked occlusion of T0 can serve there too. Decide by the limit (5 storage
     textures) and not by the name of the backend, because other GPUs may offer more.
   - Native has everything.
3. **Filter effects before they reach the camera.** One effect too many stops the renderer instead of being ignored, and Bevy's default
   `RenderErrorHandler` then quits the whole application (`bevy_render/src/error_handler.rs`). So this rule belongs in `ts_quality`
   with a test, and G6 should start every tier once on WebGL2.
4. **Serve Brotli, and keep gzip for plain http.** Hold the budget against gzip as long as players may arrive over plain http.
   With 1.0 MB left there, game code and further crates need watching from M1 on.
5. **Keep the plan to merge geometry by chunk.** WebGL2 has no batching on the GPU, as the plan expected.

## Notes for M1 item 1.6

`web/index.html`, `web/boot.js`, `tests/boot.test.js` and `tests/page.test.js` are written to be taken over.

- **What the game has to provide** stands at the top of `boot.js`: the events `thespade:ready` and `thespade:failed`, and with test
  hooks the exports `state()` and `command(json)`. `src/browser.rs` shows both, `src/probe.rs` shows how a render error reaches the page.
  Without `RenderErrorHandler` and the panic hook the page would only notice a failure through its time limit.
- **File names** stand in `#boot-config`, so the build can write hashed names there without touching the script.
- **After a fallback** the address keeps `?backend=gl&gpu-failed=...`. That prevents a loop, but a bookmark then stays on `gl`.
- **After the first frame** `boot.js` ignores failures. A lost graphics device during play is the game's task.
- **The https hint** comes back on every visit over http. It should be remembered with the settings once it was closed.

## Not verified

- WebGPU without test switches, on other GPUs or on other systems. No browser on this laptop offers it.
- Edge and Safari. The page gives no menu names for them.
- The menu names for Chrome, Brave and Firefox come from the Italian language files installed here. Nobody clicked through the menus.
- The effect matrix ran on WebGL2 only in Chrome. Brave and Firefox ran the effects of T0.
- The https address behind the hint (S5 builds that server), a lost WebGL context, memory, and frame times (S2 measures them).

## Conditions

- **Machine:** Intel Core i7-10610U with UHD Graphics (CML GT2), Mesa 26.0.7, Linux 7.0.10, screen 1920x1080 at 110 % desktop scale.
- **Browsers:** Chrome 155.0.8059.39, Brave 155.0.8059.40, Firefox 151.0.2, installed versions with a new profile for each run,
  window of 1280x720 CSS pixels or full screen. Internal resolution is always the canvas size (render scale 100 %).
- **Power:** in every timing run and every matrix run `/sys/class/power_supply/AC/online` was 1 and the battery was charging; the JSON
  files record both per run, with times in UTC. An earlier timing series was thrown away: the laptop ran on battery (13 to 19 W) from
  16:34 to 16:36 local time, in the middle of it. The history of UPower also shows battery power from 10:12 to 10:52 local time, so
  every benchmark should record this.
- **Load:** other agents were building and running browsers all the time. One browser or game window was open at a time (`browser.lock`).
