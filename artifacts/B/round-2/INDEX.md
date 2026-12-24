# Evidence of round 2 (24 December 2026, afternoon): the base game with all repairs of round 1

State: main at the commit named in `state.txt`. The three judges for function, platforms and Italian have already judged (see
`artifacts/B/round-2a/INDEX.md`); their findings are repaired in this state.

## What is what

| Path | What it is |
|---|---|
| `play/` | A whole play-through in real Chrome 155 with real mouse and key events: title, new game, run, climb, vines in a row, fight, seed, save, reload, continue, and on to the ending. One picture and one state (`.json`) after every step, `report.json` |
| `films/chrome-films/` | Films as folders of numbered pictures, with one sheet `<name>.jpg` each: `pages` (every page of the menu), `corsa` (running), `scala` (climbing), `giro` (looking around on a platform), `volo` (vines), `cammino` (the way to the first seed), `troll`, `caduta` (falling in a fight), `drone`, `ragno`, `agguato` (an ambush), `finale` (the ending). While a film is made, the game runs slower: 8 ms of the game in one frame. The hero is brought to some places by test commands; everything else are real events |
| `gallery/chrome-gallery/` | Every hero with both weapons and both powers against an enemy, `<hero>-<deed>-1.png` to `-6.png` in slow motion |
| `chrome/` | Places of the forest in Chrome at 1920x1080, quality *Media*: 3D image 1600x900, the whole forest. That is more than *Automatica* shows on this laptop; `play/`, `films/` and `gallery/` show what the player gets here |
| `view1/`, `view/` | The desktop program without a window, 1280x720: loading, title, menu, heroes, first seconds, vine, seeds, altars, heart, pause |
| `speed/` | Measurements on the quiet laptop, full screen, on mains power: Chrome and the desktop program |
| `../round-1/` | The same before the repairs, to compare |

The browser runs on an invisible second screen with the real graphics chip. Nobody has listened to the sound.

## Repaired since round 1

| Finding of round 1 | What changed |
|---|---|
| PX-01, VR-2: looking around on a platform showed his neck or bark | The camera keeps the hero in view and never flies through him; the view goes where the hand turns it (`films/…/giro`) |
| PX-02: aimed at enemies behind trunks | Only at enemies in plain view, or at the one that was clicked while the player saw it |
| PX-03: the golden marker jumped | It keeps its seed until that is taken or another one is close by, also after *Continua* |
| PX-04: "Afferra la liana" led back down the ladder | At a ladder the prompt says "Sali" or "Scendi", and a climbed ladder is not offered again at once |
| PX-05: a click on an enemy moved nobody | A hero with a close-combat weapon runs to him, and Enter on the way strikes on arrival |
| PX-06, VR-4: webs like grey ropes | Thin, irregular, hung between trunks and stones, not where the camera stands |
| PX-07: a queued press struck after the roll, a held key did nothing | A press counts for 0.35 s, a roll or a power clears it, a held key goes on striking |
| PX-08: nothing said that a seed lies on a platform | An arrow with the metres up or down, and light on the ground around that tree |
| PX-09: signs in a fight were hard to read | Names of places wait while an enemy is near, a new level is told at the lower right, the arrow over the target is red |
| PX-10, VR-10: nothing showed movement | `films/` and `gallery/` |
| VR-1: twigs seen from their edge were green streaks | They turn towards the camera or fade |
| VR-3: loose lianas ended before the camera | They hang from trunk to trunk or end high above the hero |
| VR-5: everybody seemed to float | A soft dark spot where feet meet the ground |
| VR-6: a dotted bright line under the huts | Gone |
| VR-7: the ground picture was stretched on slopes | It keeps its size there |
| VR-8: mud like a rock with antlers, leaves of 30 cm | Mud looks like mud, leaves are 5 to 12 cm long |
| VR-9: floor boards on cut faces of stumps | Annual rings |

New as well: climbing plants in several layers on the bark, sounds that go on without a gap.

## The judges of this round, and what changed afterwards

Function, platforms, Italian (morning, see `../round-2a/INDEX.md`) and player experience, looks, speed (13:10 to 13:24, notes in `notes/`).
Pass: Italian, function after repairs, looks, speed. Player experience asked for two repairs, both made.

Rubric (plan §7.2), average 3.25, nothing below 3: light 3.5, materials 3, plants 3, vines 3, characters 3, effects 3.5, interface 4,
steadiness of the picture 3.

| Finding | What changed |
|---|---|
| PX-12: a fern hid the hero in an ambush | Leaves between the camera and the hero thin out around him (`fern2/`, `films1/…/agguato`) |
| PX-11, VR2-1: the wreath of a vine swung through the camera | Vines are not drawn within a metre of the eye (`films2/…/volo`) |
| PX-14: a troll below the picture | The red arrow stays at the edge of the picture and points to him |
| VR2-2: a slit under the walls of the huts | The wall stands exactly on its floor (`chrome2/00-title.png`) |
| VR2-3: lianas like folded wire | They wind less, so their ten pieces look like a curve again |
| VR2-4: a tree with a seed seemed to hover | The light on the ground begins outside the bark |
| VR2-5: a beige curtain beside a seed | Its beam gets narrow for whoever stands beside it |
| VR2-8: an O of the compass read as a C | A letter is whole or away |
| PERF-2, PERF-3: two targets of the plan | ADR-001, rows 18 and 19 |
| PERF-6: Firefox is less smooth | The guide says so |
| PX-13, VR2-6: a trunk hides the hero for up to 0.7 s | Known. A shorter wait made the camera jump 13 times in 20 minutes instead of 5 (test `it_never_jumps_into_the_neck_of_the_hero`) |

## Measured (24 December, quiet laptop, mains power, full screen, *Automatica*)

The final state, 14:00 to 14:05 (`speed3/`). Desktop and Brave are from 12:41 to 12:51 (`speed/`), before the last small repairs.

| Player | Pictures a second | 95 % / 99 % / longest | 3D image at least | Title: first / second start |
|---|---|---|---|---|
| Chrome 155 | 59.0 | 18.8 / 20.3 / 41.2 ms | 1280 x 720 | 12.4 / 5.9 s |
| Brave 155 | 59.1 | 18.6 / 20.0 / 36.7 ms | 1280 x 720 | 12.8 / 6.1 s |
| Firefox 151 | 53.3 (44.8 before the repair below) | 31.7 / 36.7 / 55.3 ms | 1280 x 720 | 11.7 / 8.7 s |
| Desktop program | 56.7 (40 in its first 13 s, because the window manager keeps time for itself; 58 to 60 afterwards) | 33.8 / 35.2 / 37.5 ms | 1280 x 720 | 2.7 / 2.8 s |

The limits of the base game (plan section 9 B) are for Chrome, and Chrome keeps all of them. The program in `web5/` is 63.4 MB and 16.4 MB
packed. The tab takes 850 MB of memory in play and 1.45 GB for a moment while it loads (`speed2/memory-chrome.txt`).

**Firefox and the first swing.** From the first swing on its WebGL thread needed 21 instead of 3.4 ms for every picture. Its own profiler named
the function: it checks the lists of corners of the whole forest again whenever one mesh writes into the buffer that all of them share, and the
vine that moves did so in every frame. Such a vine now has no list (`crates/world/src/ropes.rs`): 4 to 5 ms.

## Known and accepted for the base game

- One forest area of 280 m, one kind of enemy per family, no water, no gamepad, no key remapping, no HTTPS (plan section 0.1).
- Stiff hair; the crossbow touches the neck of Zeno; railings of platforms do not stop anybody.
- Hint timings are constants; learnt hints survive a new game.
- Windows and macOS programs could not be started here. No hand has tried the trackpad, no ear the sound.
