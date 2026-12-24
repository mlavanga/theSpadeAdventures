# Evidence for the first three judges of round 2 (24 December 2026, 12:10)

The judges for function, platforms and Italian look at the code, the texts and the runs that exist, while the last repairs of round 1 (camera,
aiming, display) are being finished. The judges for the feeling of the game, for the picture and for speed follow on the final state.

State of the tree: main at `7767dd7` plus the uncommitted work of three repairs (crates/camera, crates/combat and crates/rules, crates/hud and
crates/story and crates/ui with assets/i18n and GUIDA.md). A test that fails in `crates/combat/tests/aiming.rs` belongs to a repair that is under way.

## What exists now

| Path | What it is |
|---|---|
| `artifacts/B/round-2/films0/chrome-films/` | Being made right now: real Chrome 155, WebGL2 on the graphics chip, website of 11:50 with all repairs of round 1. `pages/` shows every page of the menu; `corsa`, `scala`, `giro`, `volo`, `cammino`, `troll`, `caduta`, `drone`, `ragno`, `agguato`, `finale` are films: a folder of numbered pictures and one sheet `<name>.jpg` each. The hero is brought to some places by test commands; everything else are real key and mouse events |
| `artifacts/B/round-2/view/` | The desktop program without a window at 11:59: loading, title, menu, choice of the hero, first seconds, a vine, seeds, altars, the heart, pause |
| `artifacts/B/round-1/play/` | A whole play-through in Chrome at 10:15: title, new game, run, climb, eight vines in a row, fight, seed, save, reload, continue |
| `artifacts/B/round-1/gallery/chrome-gallery/` | Every hero with both weapons and both powers, `report.json` with the state after each |
| `artifacts/B/play/{chrome,brave,firefox,desktop}/report.json` | Play-throughs in all browsers and with the desktop program at 02:10 to 02:35, before the improvements of the morning |
| `artifacts/B/play/ending/` | One run to the ending |
| `artifacts/B3/platforms/` | `play/webkit` (the engine of Safari), `play/chrome-lan` and `play-repair/chrome-lan` (over the network address), `4k`, `package` (the package for Linux started from an empty folder), `logs` |
| `artifacts/B/round-1/repair/` | What was repaired after round 1, with logs, pictures and tests before and after |
| `README.md`, `docs/ARCHITECTURE.md`, `GUIDA.md`, `assets/LICENSES.md`, `docs/adr/`, `docs/STATUS.md` | Documents of the project |

## What comes later on the final state, so its absence now is no finding

1. `cargo xtask ci`, `cargo xtask platforms` and the play-throughs in Chrome, Brave, Firefox, WebKit, over the network and with the desktop program,
   one of them to the ending (about 15:30).
2. Frames per second, loading times and the number of draw calls on a quiet laptop.
3. The packages for Linux and Windows (from 15:00). `dist/` holds an old one for Linux only. An earlier Windows package was built on
   24 December and its programs needed no library that Windows lacks.
4. Nobody can start the game on Windows or macOS here, and nobody can listen to the sound. That is said in `README.md` and stays so.

## Known, need not be reported again

- One forest area of 280 m, one kind of enemy per family, no water, no gamepad, no key remapping, no HTTPS: they belong to the full game
  (plan §0.1 and §9).
- `comando-bersaglio` in `assets/i18n/it/ui.ftl` and line 52 of `GUIDA.md` still say that a click on an enemy only makes him the target. Since
  11:55 a hero with a close-combat weapon also runs to him. The texts follow with the repair of the display.
- Enter pressed while the hero runs to a clicked enemy strikes the air. It will wait until he is there.
- Hint timings are constants in `crates/hud/src/hints.rs`; learnt hints survive a new game.
- Hair is stiff; braids and bob do not swing.
