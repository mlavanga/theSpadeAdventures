# Small things for later

What reviewers, judges and builders of the base game found and nobody has repaired, sorted by the crate that owns it. None of it stops anybody
from playing. Whoever works on a crate in a later milestone takes its lines along and deletes them here.

| Where | What | From |
|---|---|---|
| `camera` | A trunk between the camera and the hero may hide him for up to 0.7 s, also in a fight and at the moment he takes a seed. A shorter wait made the camera jump 13 times in 20 minutes instead of 5 (`it_never_jumps_into_the_neck_of_the_hero`). An idea: in a fight wait 0.3 s at most, then go around faster | PX-13, VR2-6 |
| `camera` | It does not make way for a drone; the beam of a ladder is described twice (`flora/src/props.rs` and `Beams::of`). A test at all eleven ladders belongs into `bins/thespade/tests` | movement r2, r5 |
| `player` | Whoever holds the button and points at the next platform gets to the rim and waits there for ever; only a new click takes the vine. A click a person would make, but he might expect to go on. The playing script now clicks again as well (`e2e/play/player.mjs`, `runTo`) | last run in Firefox |
| `combat` | Tuning constants `STEP`, `BRIEF`, `END`, `BRAKE`, `JERK`, `PATIENCE` belong into the data files | fights-3 |
| `combat`, `contracts` | The map from matter to harm exists twice; `Strike` could name its weapon or power | fights |
| `hud`, `enemies` | The rule what hides an enemy from the pointer exists twice (`pointer.hidden` in hero.ron, `aim.behind` in rules.ron, both 1.5: change them together). It belongs into `ts_contracts::pick`. A clicked enemy behind a trunk shows arrow and life at full strength | function |
| `hud` | The hint "Invio per attaccare il nemico" also stands there when nobody is the target. Timings of the hints are constants in `hints.rs`. Learnt hints survive a new game | interface-5 |
| `story`, `audio` | The sound of a line of the story comes when it is written, in a fight up to 15 s before its words | interface |
| `ui` | Minutes of play in the menu were never watched for an hour; no lasting test goes from a damaged or newer saved game to what the menu says (templates in `artifacts/B3/interface/tools`) | interface-6 |
| `audio` | Wants `Sound::Voice(EnemyKind)`, `Struck { kind, by }` and the speed of a landing in the contracts. Nobody has listened with ears | sound |
| `animation`, `assets/characters` | Zeno's crossbow passes his neck while he aims; braids and bob are stiff; loading of the models was never measured alone | looks-2 to 4 |
| `animation` | Ambra's right hand reaches the string of the bow in one leap (0.66 m). Toro's hammer comes down on his right side while he walks to the right, about 54° beside the enemy: hips turned less aside in a blow would help. Feet slip by up to 14 cm in random plays; in one of 64 random plays a hand hopped 53 cm at the end of a blow with the blades | K6 |
| `camera` | Fight against a lord: a roll back towards him often ends the flight (56 of 144 under 6 m). In dense wood it finds no free place in 347 of 1512 cases; what stands between camera and hero could thin out like leaves. With the calm view the hero is hidden for 8 to 9 % of the time if the player keeps turning | E14 |
| `render`, `input` | The question whether somebody plays with fingers (`pointer: coarse`) is asked twice: `is_handheld` in render/pace.rs, `is_for_fingers` in input/dom.rs | N1 |
| `enemies` | The cost of finding ways while enemies pursue was never measured on a quiet laptop. `Director::reach` also counts ambushes that were called off | movement |
| `rules`, `encounters` | Medio is hard for a beginner: 57 % of the ambushes are won | fights |
| `flora`, `world` | Sizes of the snags have no effect (forest-6); railings of platforms stop nobody; the foot of some trees with platforms meets the ground with a hard edge; a thick winding vine can stand right before the camera | forest |
| `materials` | The dark spot under feet reaches past the rim of a platform; the ground could take four instead of two samples at a flat angle (`photos.rs`) if speed allows; the glow of the vines that can be grabbed, `shafts`, `pollen` and `SOFT` are worth another look | surfaces-3 |
| `render`, `quality` | The desktop program runs with 40 pictures a second in its first 13 seconds, whatever is drawn, because the window manager keeps time for itself. In Firefox the governor raises the number of pixels although only 50 pictures a second come. The step of quality found last could be remembered for the next start | round 2 |
| `ui`, `hud` | Two apps side by side on a phone (426 x 411 points): the card *La tua partita* covers Salva, Mappa and Superpoteri on the page of the pause, the page of the heroes covers names, the page of the superpowers is wider than the window (Zeno's tab lies outside), and the compass lies on the bars. Pictures: artifacts/full/N1/life/side-by-side.jpg, artifacts/full/N1/review/sheet-half.jpg | N1 |
| `app` | While the phone rings Android shows only a banner, and the game goes on below it. In the background the stream of the engine goes on in silence, so the sound of the phone does not rest | N1 |
| `quests` | Whoever answers Mirta's request with "Più tardi" and then beats all three lords hears "Volevo chiederti di affrontare i tre Signori…", although she has asked already | A12 |
| `flora`, `worldgen` | The Radura delle Ossa has no bones to be seen; a few would justify its name. A thick vine may stand right before the camera at the Arco as well | A12, W7 |
| `world` | The budget was measured for pictures of 16:9. A phone (19.5:9) or a monitor of 21:9 shows more forest at the sides. With *Alto* up to 44 blocks at the far end come late while the view distance rises; a vine changes its shape visibly at 45 m times `Detail::reach`, because the coarse mesh draws other random numbers than the fine one | W5, W7 |
| `map` | On an overloaded computer the map of the virtual phone stayed paper with symbols for more than a minute: worth a look on a real phone | T4 |
| `net`, `ui` | Firefox takes 8.7 s to the title at the second start, 0.7 s more than Chrome may take | round 2 |
| `app` | The window on Wayland has no icon of its own in the task bar | round 2 |
| `thespade-server` | The test `of_two_starts_at_once_one_serves` waits for a fixed 200 ms | platforms |
| root | The lint for unused dependencies is off; `spikes/` can go once its last code has moved (tools for the characters, the page for the trackpad) | integrator |
