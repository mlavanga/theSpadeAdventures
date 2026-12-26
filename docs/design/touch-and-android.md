# Touch screens and the app for Android

24 December 2026. The owner wants the game on Android as well: "we do not have Tab, Shift or the trackpad", so icons on the screen, tested on
phone and tablet. Items: T1 input, T2 display, T3 pages, N1 the app, T4 the trial. Types: `crates/contracts/src/touch.rs`.

**One set of controls for both:** the same fingers work in the app and in the browser of a phone or tablet that opens the address of the server.
Everything counts in logical pixels (dp): 160 of them are 2.5 cm on every screen. We try three screens: a small phone 740 x 360, a usual phone
915 x 412 (density 2.6) and a tablet 1280 x 800 (density 2). Landscape only. The owner's own devices (section 6) are nearly the same: 891 x 411 and 1280 x 854.
Whoever makes pictures for one tablet only takes 1280 x 854.

## 1. What a finger does (T1, `crates/input`, `web/index.html`)

A finger gets its job where it touches down and keeps it until it lifts. Up to ten fingers at once; two thumbs and one more must always work.

| Finger goes down | Job |
|---|---|
| on a `Pad`, or within 8 dp of one (the nearest counts) | Does what the key of that `Control` does: pressed at once, held until it lifts, even if it slides off. If it moves more than 12 dp it also turns the view, so that one thumb can strike and aim |
| in the left 45 % of the screen, below its upper quarter | The stick, as soon as it has moved 8 dp. Its middle is where the finger went down. Reach 52 dp: dead below 12 % of that, full speed at the end; the direction counts exactly. If the thumb goes further, the middle follows, so that turning round is quick |
| anywhere else | Turns the view, 0.0055 radians per dp (`camera.ron`). A second one there: the distance between the two zooms, their common way turns |
| ... and lifts within 0.3 s after less than 12 dp, not on a pad | A tap: a click on the world at that place, also in the left part. Runs there, climbs, catches, picks an enemy, talks |

- `Means` becomes `Touch` with the first finger and `Keys` with the first key, mouse button or movement of a mouse. Browsers send a movement of a mouse after
  a touch: only `pointerType` "mouse" counts there. A trackpad is a mouse.
- `Fingers` says what is held, for the display. `Intent.pointer` is `None` except in the step of a tap: then the rules for "no pointer" hold, which look
  straight ahead. The stick fills `Intent.go` with its share of the speed and ends a way or a journey as the keys do.
- What the interface has under the finger belongs to the interface, as with the mouse. While the game is paused or a page is open no finger moves the hero.
- Losing the focus, `pointercancel` and a page that is hidden lift all fingers.
- Browser: `touch-action: none` is there. New: a fingertip never selects, enlarges, scrolls or goes back; the first tap wakes the sound (browsers accept
  only `pointerup`, `touchend`, `click` and keys for that); on a touch screen the first tap on a page asks for full screen and, where the browser
  can do it, for landscape; upright the page says "Gira il telefono di lato per giocare" over everything (plain HTML and CSS, no code of the game).
  On an iPhone there is no full screen for pages: everything has to work without it.
- App: winit sends `WindowEvent::Touch`; the engine passes `TouchInput` on.

## 2. The display (T2, `crates/hud`)

With `Means::Keys` nothing changes. With `Means::Touch` the buttons are drawn as round glass with the icons that we have, and no key is shown anywhere.
The display is laid out for `TOUCH_DESIGN` (900 x 420); `ts_ui` sets the scale while the game runs.

```text
 seeds  task                  compass                      sheet  map  pause
                                                               
                                                        dodge
 life, energy, level                              flask          power 2
     (stick appears                         weapon                    
      under the thumb)                            power 1    ACTION
```

- **ACTION** is Enter: 84 across, always the same place, lower right. Its picture says what it does now: the weapon in hand, vine, ladder, let go, seed, heart, talk; the word
  stands beside it, so the prompt in the middle goes. It is golden when it does anything but strike.
- The two superpowers 62, with the ring of recharging and the seconds, grey without energy. Dodge 56. Flask 48 with its number, gone when empty.
  One button 48 for the weapons, with the picture of the *other* one: its `Pad` is `ArmaUno` or `ArmaDue`, whichever is not in hand.
- Sheet, map and pause 44, upper right. Life, energy and level go to the upper left, below the seeds, because thumbs cover the lower corners.
- Nothing to press is smaller than 44 or nearer than 8 to the next one; every button lies within 230 of the lower right corner, where a thumb gets without
  letting go; 16 from the edges, because glass is round there. On a tablet the group sits 60 higher.
- The stick is drawn only while a thumb is on it, faint rings in ivory. A pressed button shines at once and grows a little.
- Hints of the first lesson in words for fingers, with the picture of the button or of a hand in front: "Trascina il pollice a sinistra per correre", "Tocca una
  liana fiorita per afferrarla", "Tocca per attaccare", "Trascina a destra per girare la visuale". One key of the hint in `Options.learnt` for both.
- Nothing covers the hero. Draw calls stay below the limit of the display.

## 3. The pages (T3, `crates/ui`)

- `screen::fit`: with `Touch` and a running game the scale is the smaller share of `TOUCH_DESIGN`, between 0.8 and 1.6. On pages it is what is needed so that
  every text is at least 12 dp high in its line height, everything to press at least 44 x 44 dp, and nothing is cut off on the three screens.
  What does not fit scrolls under the finger, with a little momentum and without jumping back; a list that scrolls shows that it goes on.
- A tap chooses, and nothing is lit because a finger was there a while ago. Sliders follow the finger. The map moves with one finger and grows with two; a tap on a place
  travels there. The sheet and the choice of the hero work by tapping and swiping.
- The back key of Android arrives as Esc: it closes the page on top, else it opens the pause.
- The page of the controls shows gestures and buttons instead of keys while `Means` is `Touch`; the page that changes keys is hidden then. Full screen is hidden in the app.
- With keys everything looks and works as before.

## 4. The app (N1: `bins/thespade-android`, `xtask`, `crates/app`, `crates/net`, one file of `crates/audio`)

- A small crate with the parts of the game and `#[bevy_main]`; `NativeActivity`, so there is no Java code and no Gradle. One APK for arm64 phones with
  Android 9 (API 28) or newer, `targetSdk` 34, with which the back key is an ordinary key. The window goes around the hole of the camera
  (`windowLayoutInDisplayCutoutMode` = `shortEdges`), and `crates/app/src/hole.rs` keeps texts and buttons away from it.
- `cargo xtask android` builds the library, puts the APK together with `aapt2`, `zipalign -P 16` and `apksigner` of the Android SDK and signs it with the
  debug key of this computer (`~/.android/debug.keystore`, made with `keytool` if it is missing). It says in one line what to install if something is missing:
  NDK, build tools, Rust target. `cargo xtask dist --archive` takes the APK along if the SDK is there. Result: `dist/TheSpade-android.apk`.
- The files of `assets/` are in the APK and come through the engine's reader for Android; nothing else may open files by path. The saved game and the options lie in the
  folder that the app has for itself (`AndroidApp::internal_data_path`), in the same database as on the desktop.
- Full screen without the bars of the system (they come with a swipe from the edge), the screen stays on, only landscape, both ways round.
- Going to the background: pause, save at once, silence. Coming back: the pause page, the same place, sound after *Riprendi*. The system may end the
  app at any time while it is away: nothing may be lost then.
- If there is no Vulkan or the graphics chip fails, the player reads why, in Italian, instead of a black screen.
- Icon and name "TheSpade Adventures". No permissions at all; only a build for tests may use the network, for the script that plays.
- The quality starts at *Medio* and follows the time of the pictures as on the desktop; phones with sharp screens draw fewer pixels (at most 1280 x 720 at the start).

## 5. The trial (T4)

- A script plays by touch alone in Chrome with the sizes of phone and tablet: new game, run, climb, catch four vines in a row, fight with both powers, dodge, change
  the weapon, drink, map, pause, options, save, load again. Pictures of every page and of the display on all three screens, looked at.
- The APK in the emulator (`-gpu host`, without a window, only one at a time): install, start, a new game, home key and back, back key, end the process, *Continua*.
- For the hour with the owner's phone: one command that installs, plays by itself for ten minutes, writes down pictures per second, memory, temperature and log, and
  leaves the rest of the time for thumbs. `docs/PHONE.md` says what to do in which minute.

## 6. The owner's devices

The owner tries the app on a **Samsung Galaxy S26 Ultra** (lent to us for one hour at most) and, without us, on a **Xiaomi Pad of the latest generation**. The numbers
are from memory and nobody has looked them up: `adb shell wm size` and `adb shell wm density` tell the truth, and nothing may depend on them.

| | Pixels | In points, on its side | Pictures a second |
|---|---|---|---|
| Galaxy S26 Ultra, 6.9 inches | 3120 x 1440, as sold usually set to 2340 x 1080 | about 891 x 411 (density 3.5 or 2.6) | up to 120 |
| Xiaomi Pad, about 11 inches | 3200 x 2136, that is 3:2 | about 1280 x 854 (density 2.5) | up to 144 |

- Both chips are far stronger than this laptop. The quality starts at *Medio* with at most 1280 x 720 pixels and must be able to climb from there, in quality and in pixels.
- **60 pictures a second, evenly.** On a screen with 120 refreshes a picture that takes 8 to 16 ms would stay now for one, now for two of them, and the phone would
  get hot for nothing. The app asks the system for 60 (`WindowManager.LayoutParams.preferredRefreshRate`, by JNI beside the full screen).
- The hole for the camera lies in the middle of a short side: nothing to read or to press may lie there.
- The S Pen of the phone counts as a finger.
- **How the app gets there.** Phone, by cable: "Debug USB" in the developer options; Samsung's *Auto Blocker*, which is on when the phone is new, refuses commands by cable
  and apps from outside its shop, so it has to be off for that hour. Tablet, without a cable: copy `TheSpade-android.apk` to it, open it in the file manager and allow
  "Installa app sconosciute" for that program; Xiaomi shows a warning with a countdown before. By cable it also wants "Installa tramite USB". `docs/PHONE.md`
  tells the owner exactly that, and the script of the trial names the cause if a phone does not answer.
- The emulator can play both: `adb shell wm size 1440x3120; adb shell wm density 560`, and `2136x3200` with `400`.
