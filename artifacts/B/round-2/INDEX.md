# Evidence of round 2 (24 December 2026, afternoon): the base game with all repairs of round 1

State: main at the commit named in `state.txt`. The three judges for function, platforms and Italian have already judged (see
`artifacts/B/round-2a/INDEX.md`); their findings are repaired in this state.

## What is what

| Path | What it is |
|---|---|
| `play/` | A whole play-through in real Chrome 155 with real mouse and key events: title, new game, run, climb, vines in a row, fight, seed, save, reload, continue, and on to the ending. One picture and one state (`.json`) after every step, `report.json` |
| `films/chrome-films/` | Films as folders of numbered pictures, with one sheet `<name>.jpg` each: `pages` (every page of the menu), `corsa` (running), `scala` (climbing), `giro` (looking around on a platform), `volo` (vines), `cammino` (the way to the first seed), `troll`, `caduta` (falling in a fight), `drone`, `ragno`, `agguato` (an ambush), `finale` (the ending). While a film is made, the game runs slower: 8 ms of the game in one frame. The hero is brought to some places by test commands; everything else are real events |
| `gallery/chrome-gallery/` | Every hero with both weapons and both powers against an enemy, `<hero>-<deed>-1.png` to `-6.png` in slow motion |
| `chrome/` | Places of the forest in Chrome at 1280x720: start, forest, platform, seeds, looking around |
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

## Known and accepted for the base game

- One forest area of 280 m, one kind of enemy per family, no water, no gamepad, no key remapping, no HTTPS (plan section 0.1).
- Stiff hair; the crossbow touches the neck of Zeno; railings of platforms do not stop anybody.
- Hint timings are constants; learnt hints survive a new game.
- Windows and macOS programs could not be started here. No hand has tried the trackpad, no ear the sound.
