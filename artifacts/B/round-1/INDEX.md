# Evidence of the base game, round 1 (24 December 2026)

State: the code of commit `39f9d71`, built at 10:24. Finished at that time: fights, enemies,
movement, looks, light and surfaces, forest. Still in their last repair: interface (texts and hints are nearly final), sound, platforms.
Everything was made by the orchestrator while other agents worked on the laptop, so **nothing here says anything about speed**. A later
round measures that on a quiet machine, together with the play-throughs in all browsers.

| Folder | What it is |
|---|---|
| `chrome/` | Real Chrome 155, WebGL2 on the Intel UHD chip, full screen 1920 x 1080, quality `medio` (3D picture 1600 x 900), hero Ambra. Played by a script with real key and mouse events; the hero is put to the places with the test command `teleport`. Names below |
| `gallery/` | Real Chrome, window 1280 x 720: each hero with both weapons and both superpowers, taken in the middle of the move, `report.json` with the state after each |
| `gallery/chrome-gallery/<nn>-<hero>-<arma or potere>-<1 or 2>.png` | One picture per move, the best of its series; `<hero>-<...>-<1 to 6>.png` are the whole series of each move, a few tenths of a second apart |
| `play/` | A whole play-through in Chrome at 10:15 with real events: title, new game, run, climb, eight vines in a row, fight, seed, save, reload, continue. `.json` is what the game says about itself at that moment. The plants have changed a little since then |
| `draws-*.txt` | Draw calls and triangles at fixed places, counted in the browser |
| `view/` | The desktop program without a window, 1280 x 720, quality as on this laptop: loading, title, menu, choice of the hero, first seconds, a vine, seeds, altars, the heart of the forest, pause |
| `chrome-0947/`, `view-0947/` | The same before the last work on the plants, only for comparison |
| `web/` | The website that was played (not optimised, with test hooks; not versioned) |

Names in `chrome/`:

| Pictures | Place |
|---|---|
| `00-title`, `00-menu`, `00-new-game` | Start of the game |
| `01-start-0` to `-3` | Start in the village, view turned by 90 degrees each |
| `02-seme-<n>-a`, `-b` | The three seeds with their guards, 9 m and 14 m away, from two sides. Guards may attack while the picture is taken |
| `03-ceiba-30m`, `-12m` | The great tree in the middle |
| `04-altare-<n>` | The five altars |
| `05-bosco-<n>` | On the way between places, not chosen for their looks |
| `06-piattaforma-*` | On the first platform, 11 m up, view turned by 90 degrees each |
| `07-liana-*` | Swinging on a vine |
| `08-corsa-*` | Running, about one picture every 0.4 s |
| `pictures.txt` | Place of the hero, size of the 3D picture and number of enemies for each picture |

Known and accepted for the base game, no need to report it again: one forest area of 280 m, one kind of enemy per family, no water, no
clouds that move, no rain; hair is stiff; the leaves of the climbing plants look flat from close by; the full game (M2 to M7) adds these.
