# Spike S3: keys, wheel, pinch, drag, full screen and focus in the browser

## Question

Are Enter, Tab, Shift, wheel, pinch, right-drag, full screen and loss of focus captured correctly in the browser, also from a
trackpad (plan section 9)? The answer feeds items 1.7 and 3.6.

## Answer

**Yes, as far as programs can test it: in Chrome, Brave and Firefox every input arrives correctly if the game listens to the
page itself.** The input messages of the engine miss the pinch, the end of full screen and the focus of the page. The real
trackpad still has to be tried by a person.

- **Fixed steps need a queue of presses.** `ButtonInput::just_pressed`, read in the fixed step, counted 40 presses 107 to 109
  times while frames were slow. At 60 fps it was right this time, but in earlier runs it counted 60 presses 57 to 70 times. The
  queue delivered every press exactly once.
- **One case is out of reach:** Firefox opens its own menu for Shift + right click. Space dodges without opening anything.
- **Not verified: the physical trackpad.** `/dev/uinput` is closed and there is no `sudo`, so no program can move it. The tests
  imitate its events inside the browser. The owner can try the real one in two minutes ([checklist](#checklist-for-the-owner)).

## How to repeat it

From the repository root, with `cargo` on the PATH:

```
cargo clippy -p spike-s3-input --all-targets -- -D warnings
cargo clippy --target wasm32-unknown-unknown --profile web -p spike-s3-input -- -D warnings
cargo fmt -p spike-s3-input --check
cargo test -p spike-s3-input
cargo xtask build-web -p spike-s3-input --backend gl --out dist/spikes/s3-input
node spikes/s3-input/verify.mjs --out artifacts/M0/s3-input          # --browser firefox runs only that one
```

The 41 unit tests cover among others: a press shorter than a step arrives exactly once at seven frame lengths from 4 to 100 ms,
auto-repeat does nothing, pixels and lines zoom alike, and 100,000 events and steps in random order lose or double no press.

`verify.mjs` takes the focus of the desktop, for up to two minutes per browser. It waits until nobody has touched the keyboard or
the trackpad for ten seconds and takes `target/browser.lock` by itself. If the page loses the focus to a person or to another
program, the run says nothing about the page: it is thrown away, listed under `disturbances` in `verify.json` and repeated. A
check that fails without such a reason counts at once.

## Which approach for which input

| Input | Use | Because |
|---|---|---|
| Enter, Tab, Shift, Space, P, Esc, F | `keydown` and `keyup` on `window`, capture phase, named by `event.code`; ignore `event.repeat`; prevent the default only for keys of the game | The engine hears keys only while the canvas has the focus. By default it also blocks F5, F12 and Ctrl+R |
| Presses in the fixed step | A queue per action (`StepInput::pressed`); each press waits for exactly one step. `held` tells what is down | `just_pressed` belongs to the frame, and a frame holds no step, one or several |
| Wheel, two-finger scroll | `wheel` on `window`, not passive, default prevented. Read `deltaMode` before `deltaY`; 120 px = 6 lines = 1 page = one click | The engine reads the delta first. Firefox then converts lines to pixels: 6 lines became 132 px instead of 120 |
| Pinch | The same event with `ctrlKey` set; scale = e^(−delta / 100), at most 30 per event | The engine's `MouseWheel` does not tell a pinch from scrolling |
| Right-drag, Alt + drag, short right click | `pointerdown`, `pointermove`, `pointerup`, `pointercancel` on the canvas with pointer capture. Up to 6 px and 400 ms it is a click, beyond 6 px a drag. `contextmenu` prevented on `window` | The engine's messages work too, but its mouse buttons stay down when the focus goes |
| Full screen | F calls `requestFullscreen()` on the whole page, in the frame after the key. The end comes as `fullscreenchange` | The engine enlarges the canvas alone, without the HTML above it, and does not report the end |
| Focus | `blur` and `focus` on `window`, `visibilitychange` on `document`, `document.hasFocus()` at the start | The engine reports the focus of the canvas: a click on a button of the page would pause the game. Its `KeyboardFocusLost` comes at the end of the frame, after the fixed steps |

All of it sits behind one small interface, `InputPlugin(Source)`. `Source::Dom` (browser) and `Source::Engine` (native) only
translate events; `Mapper` decides what they mean and is tested without browser or window. Game systems read two resources:
`FrameInput` every frame (camera, pause, full screen) and `StepInput` every fixed step (actions).

## Results

Chrome 155.0.8059.39, Brave 155.0.8059.40, Firefox 151.0.2 on KDE Plasma (Wayland), 60 Hz, scale 1.1. All numbers come from the
run that ended on 2026-12-23 at 18:47, unless something else is said. Names as in `verify.json`.

| Check | Chrome | Brave | Firefox |
|---|---|---|---|
| `enter-`, `tab-`, `left-shift-`, `right-shift-` and `space-counts-once-per-press` | passed | passed | passed |
| `tab-keeps-the-focus-on-the-canvas` | passed | passed | passed |
| `a-press-and-release-inside-one-frame-is-seen-once`, `the-same-with-several-fixed-steps-per-frame` | passed | passed | passed |
| `a-held-key-does-not-trigger-again` | passed | passed | passed |
| `the-wheel-zooms-the-same-in-pixel-and-line-mode` | passed | passed | passed |
| `a-pinch-zooms-the-game-and-not-the-page`, `control-the-same-pinch-enlarges-an-ordinary-page` | passed | passed | passed |
| `a-swipe-to-the-side-does-not-leave-the-page`, `control-the-same-swipe-leaves-an-ordinary-page` | **not tested** | **not tested** | passed |
| `a-right-drag-orbits`, `alt-and-drag-orbits`, `a-right-drag-orbits-while-the-left-button-is-down` | passed | passed | passed |
| `a-short-right-click-dodges`, `no-context-menu-opens` | passed | passed | passed |
| `no-context-menu-opens-while-shift-is-down` | passed | passed | **limitation** |
| `the-browser-keeps-its-shortcuts`, `the-game-takes-its-own-keys` | passed | passed | passed |
| `f-enters-full-screen`, `leaving-full-screen-pauses`, `leaving-full-screen-with-f-pauses-too` | passed | passed | passed |
| `control-the-page-saw-blur`, `losing-the-focus-pauses`, `losing-the-focus-releases-held-keys`, `input-works-again-after-the-focus-returns` | passed | passed | passed |
| `hiding-the-tab-pauses-before-the-next-step`, `a-page-that-was-hidden-without-blur-knows-its-focus-again` | passed | passed | passed |
| `delay-from-dom-event-to-fixed-step` | passed | passed | passed |
| `the-manual-checklist-ticks-itself-off`, `the-swipe-line-ticks-with-natural-scrolling-too` | passed | passed | passed |
| `the-manual-checklist-is-finished-although-a-line-fails`, `a-failure-stays-in-the-manual-checklist`, `a-slip-is-no-failure-in-the-manual-checklist` | passed | passed | passed |
| `the-page-threw-no-error` | passed | passed | passed |

Three results need an explanation:

- **Not tested, a swipe to the side in Chrome and Brave:** nothing in the protocol makes Chrome go back, so not even the control
  works. Wheel events and synthesized scrolling with mouse and touch were tried by hand in Chrome, after a real click and with
  its feature for this gesture switched on; Brave was not tried. In Firefox two things keep the page, and each is enough alone:
  the `wheel` listener that prevents the default, and the style `overscroll-behavior: none` on `html`. The game has both.
- **The failures in the checks of the checklist are partly staged.** The pinch that enlarges the page is real in all three
  browsers, the swipe that goes back only in Firefox. In Chrome and Brave a script goes back, and everywhere a script reports the
  open menu, because a real one swallows the input that follows. These checks prove what the list makes of a failure, not when a
  browser causes one.
- **Limitation, Shift + right click in Firefox:** the menu opens although the page prevents every event of the click. The dodge
  counts and the game goes on underneath, but the menu covers the scene until it is closed.

How the input was made:

| Input | Chrome and Brave (Playwright) | Firefox (the installed one, puppeteer-core over WebDriver BiDi) |
|---|---|---|
| Keys, mouse buttons, pixel wheel | protocol | protocol |
| Press and release inside one frame | two events in one script task | the same |
| Line wheel | event made by a script: Chrome never scrolls by lines itself | test interface of the browser window |
| Pinch | `Input.synthesizePinchGesture` | test interface of the browser window |
| Swipe | wheel events to the side: the page sees them, but the browser never goes back | test interface of the browser window; for the checklist wheel events, as in Chrome |
| End of full screen | from the side of the browser: Escape through the protocol does not end it | Escape |
| Shortcuts of the browser | events made by a script; checked is that the page does not prevent them | the same |

### The engine's messages in comparison

The same page with `?source=engine`:

| | Own listeners | Messages of the engine |
|---|---|---|
| Fingers that pinch to 150 % zoom to | 150 % (Firefox 166 %) | 104 % (Firefox 106 %) |
| Six lines of a wheel zoom like | 120 px | 120 px (Firefox 132 px) |
| A swipe to the side leaves the page (Firefox) | no | no, but only thanks to the style on `html` |
| Leaving full screen pauses | yes | no |
| Presses of F until full screen is back | 1 | 2 |
| The focus on a button of the page pauses | no | yes |
| Enter counts while a button of the page has the focus | yes | no |

### Delay from key to fixed step

From the time stamp of the DOM event to the fixed step that acts on it, 100 presses at random moments. **Indicative**, because
other work was running on the computer:

| Milliseconds | Median | 95 % | Largest |
|---|---|---|---|
| Chrome | 11.2 | 21.5 | 30.7 |
| Brave | 10.2 | 19.1 | 20.3 |
| Firefox | 10.0 | 24.0 | 46.0 |

On average 8 ms of it is waiting for the next frame, whatever the approach.

## What the browser keeps

The page takes these keys, and only without Ctrl and Meta: Enter, numpad Enter, Tab, Shift, Space, P, F, Esc and Alt. Everything
else stays with the browser. Checked: F1, F3, F5, F6, F11, F12, Alt+Left, Alt+Home, Meta+R, and Ctrl with R, T, W, N, L, F, P,
Tab, +, −, 0, Shift+I and Shift+R. The list is the key table itself (`keys.rs`): a key that is bound later is taken from the browser automatically.

## Checklist for the owner

```
node spikes/s3-input/manual.mjs             # in the default browser
node spikes/s3-input/manual.mjs firefox     # or in this one: firefox, brave-browser, google-chrome
```

A page opens with eight lines in Italian. Each one ticks itself off or says what went wrong; two minutes are enough. The page
says when every line has a result, good or bad. If it is paused, a click on the scene continues. Ctrl+C ends the server.

- **A failure stays** in its line and in the file until the page is loaded again, whatever succeeds before or after it. A press
  that lasted too long or moved too far is not a failure: the line says so and waits for the next one.
- **The swipe goes both ways,** first to the right, then to the left. Only one of them can make a browser go back (`deltaX` < 0,
  measured in Firefox), and natural scrolling decides which one. It is off on this laptop, so here that should be the swipe to
  the left. The line asks for a click on the scene first: without one there is no page to go back to.
- **The results,** with the raw values of the trackpad, land in `artifacts/M0/s3-input/manual-<browser>-<date and time>.json`
  (UTC). Loading the page again begins a new file, so the failures of the first try are kept.

Only this can show:

- how large and how frequent the events of the real trackpad are when scrolling and pinching, and whether the zoom feels right,
- whether taps with one and two fingers stay within 6 px and 400 ms,
- whether dragging with the right button or with Alt is comfortable. On this trackpad the right button is the lower right corner;
  pressing with two fingers is not a right click, tapping with two is,
- whether a fast swipe to the side leaves the page in Chrome and Brave, where no program could imitate it,
- whether Esc on the real keyboard ends full screen and pauses in Chrome and Brave,
- whether the repetition of a held key is ignored.

The wheel of a real mouse is not verified either: that one click is 120 px or 6 lines is an assumption.

## Limits

- **Hidden tab:** Chrome and Brave draw no frames there, so the engine learns of it only when the tab returns. No fixed step
  runs in between, but saving or muting on the way out has to happen in the DOM listener, not in a system.
- **Pausing the clock is not enough:** the fixed steps of the current frame are already due and still run. They need a run
  condition (`page.rs`).
- **Ctrl + mouse wheel** looks like a pinch. The limit of 30 per event keeps it from jumping.
- **Firefox pinches further:** fingers that ask for 150 % gave 166 %.
- **The back button of a mouse** leaves the page in Chrome, like Alt+Left. It is left to the browser.
- **Native Linux has no pinch:** winit reports none there. Scrolling with two fingers zooms.
- **Not looked at:** the touch screen of this laptop, gamepads, AltGr as Alt, starting audio with the first key (S4).

## Recommendation

**M1, item 1.7**

1. Move `src/input/` to `crates/input`. What other crates read (`StepInput`, `FrameInput`, `Action`, `ActionSet`,
   `Interruption`) belongs in `crates/contracts`, because feature crates must not depend on each other. No game system reads
   `ButtonInput`.
2. The window of the game needs `canvas`, `fit_canvas_to_parent: true` and `prevent_default_event_handling: false`, and the app
   `Time::<Fixed>::from_hz(60.0)` (the engine's default is 64 Hz).
3. Call `Mapper::set_active(false)` while the game is paused or a menu is open. Keys stay tracked, nothing fires late.
4. Add what "hold to keep running" needs: the position of the pointer while the primary button is down. `RawInput::PointerMoved`
   already carries it.
5. Keep the styles of `web/index.html`: `touch-action: none` on the canvas, `overscroll-behavior: none` on `html`, and
   `pointer-events: none` on panels above the scene that are not meant to be clicked. The second one does not work on `body`
   alone: tried by hand, Firefox then left an ordinary page.
6. Move `WheelTuning` and `PointerTuning` to `assets/data/`.
7. Leave out the engine's `TabNavigationPlugin`, also for the menus of item 1.8: it takes Tab and Shift+Tab, the two powers.

**M3, item 3.6**

1. Remapping turns the table in `keys.rs` into data. Store the DOM codes: they equal the names of the engine's `KeyCode`
   (tested), so browser and native share one file.
2. Tune with the raw values in `manual-*.json`.
3. Tell players of Firefox to dodge with Space while Shift is down.

**Tests of the real game (S6 and later)**

1. Playwright's focus emulation has to be switched off in Playwright's own session. A session of one's own gives the page its
   real focus back, but the page still counts as visible in a hidden tab and full screen stays inside the window. See
   `useRealFocus` in `verify/chromium.mjs`.
2. Prove the focus before relying on it: open another window and wait for `blur`. While a person works at the computer the
   desktop may not activate a new window, and yet `document.hasFocus()` becomes true after a click through the protocol.
3. `verify/desktop.mjs` tells whether somebody is using the computer.

## Files

| Path | Content |
|---|---|
| `src/input/` | The input layer for M1: `dom.rs` and `engine.rs` (sources), `mapper.rs`, `presses.rs`, `keys.rs`, `wheel.rs`, `pointer.rs` |
| `src/page.rs`, `src/scene.rs`, `web/` | The page that shows what arrives, and the checklist |
| `verify.mjs`, `verify/` | Checks in real browsers |
| `manual.mjs`, `serve.mjs` | The checklist for the owner; the server on a free port |
| `dist/spikes/s3-input/` | The complete site, built, for S6 |
