# The adventure (M5): people, dialogue, tutorial, quests, map, sheet, Linfa, sound

For builders who have not seen the code. Read `docs/ARCHITECTURE.md` first. Names in `code` exist today, except those that are marked **new** and those that sections 6 and 11 introduce.

## 1. What the player gets

- In the Villaggio Sospeso stand Mirta, the keeper of the seeds, and the three guardians who were not chosen. `Invio` talks to them.
- Mirta teaches the game in a few minutes while the hero plays: pointer, Invio, vines, Tab, Maiusc. One answer skips all of it.
- Three side quests per game (four exist: the one of the chosen hero is not there). Each gives a gift that lasts and changes the forest.
- Mirta tells of the three lords (the bosses of `enemies.md`), so that players find them.
- `H` drinks Linfa and heals. `M` opens a map, `C` the sheet of the hero with the quests.
- The village and every region have music of their own, people murmur, birds come back, a bell rings.
- The main story stays as it is. Whoever talks to nobody can still finish the game exactly as today.

## 2. Decisions

| Decision | Reason |
|---|---|
| The villagers are the three heroes who were not chosen, plus one new model, Mirta | All four hero models are in memory anyway (`Wardrobe`), so they cost no download and nobody looks like a double |
| The world stands still while somebody talks: `Phase::Talking` **new** | Nobody is attacked while reading. Of all places that read `Phase` only `ts_ui` has to learn it: figures, music and camera stop only in `Paused`, `SimSet`, input and HUD run only in `Running` |
| The dialogue is a page of `ts_ui`; what is said is decided by `ts_story` | Keys, pointer, focus, sounds and `Sight` (no press before the page is seen) are already there |
| Quests are data plus one new pure crate `ts_quests` | It is tested in seconds, without the engine, and `ts_story` (1356 lines) stays small |
| Tasks only ask for what the game already knows: ways, powers, defeats, altars, places | No new things lying around, no work for the world builder |
| One quest is followed at a time | The compass has room for one golden marker |
| After the ending every `Defeat` task counts as done | Then nobody attacks any more (`ambush.rs` stops at `is_won`), so no quest can get stuck |
| Every finished quest fills the flasks; each of the four side quests gives one gift, which follows from the finished quest | Nothing extra to save |
| Linfa is only refilled at altars and by quests, no drops, no inventory | The altars stay important, and no new screen is needed |
| People stand at their places and turn to the hero; they do not walk | A walking villager needs ways, collisions and a daily routine for little gain |
| New sounds that the title does not need are made after the title (`late: true` **new**) | All waves are made while loading today; the title must not come later |

## 3. The people

Places are relative to `Places.start` and `start_yaw` (positive angle = to the right), height from `solids.ground`. *Measured in the forest of today:* the ground is free for more than 11 m on all sides except towards the altar (6.5 m away at about 80 degrees); the ladder hangs 10.9 m straight ahead, its platform is 13 m away. No ambush begins within 25 m of that altar (`altar_quiet`): the village and its platform are quiet without any change to the enemies.

| Person | Place | Look | Who they are |
|---|---|---|---|
| Mirta, la Custode dei Semi | 4.0 m, -25 degrees | **New** model: small, cloak and hood of leaves, half mask of bark, staff. Mask and hood hide a face that would look too young | Dry, warm, impatient with haste |
| Ambra | 6.0 m, -120 | Hero model, both weapons on the back | Few words, mocking, listens |
| Toro | 5.5 m, 140, beside the empty bell frame | Hero model | Gentle giant, ashamed of being moved |
| Iara | 5.0 m, 40, near the altar | Hero model | Speaks in pictures, never hurries |
| Zeno | 6.0 m, -70 | Hero model | Talks to his machines, then to people |

Clips that are already in the files: `Idle` at rest (each begins at another moment), `Talking` while they speak, `Dance` after the ending. Within 6 m they turn towards the hero (4 rad/s). They have no `Body`: enemies ignore them and nothing can hurt them.

## 4. The first minutes: quest `passi`

Hints of `ts_hud` exist for every one of these keys (`Hint::Climb`, `Grab`, `LetGo`, `Power(0)`, `Power(1)`). While a task is open its hint counts as needed, also for somebody who has learnt it before; that is all the tutorial needs on the screen.

| Task | Done when (seen by `ts_story`) | Compass |
|---|---|---|
| `Talk` | the first scene of Mirta was read | Mirta |
| `Climb` | the hero stands more than 4 m above the ground | nearest ladder |
| `Swing` | `Way::Vine` ends | nearest vine that is no ladder (three begin at this platform) |
| `Cast(0)`, `Cast(1)` | a new `Deed::Cast(0)` / `Cast(1)` in `Act` (works without an enemy) | none |
| `Talk` | Mirta gives three flasks; afterwards the main quest is followed | Mirta |

"So già cavarmela" ends it at once and gives the flasks too. It also ends by itself with the first seed or 45 m away from Mirta (`Event::Left`): then the compass shows the seed, as today. Behind the first vine (24 to 32 m from the altar) the first ambush can come: that is where Tab and Maiusc are needed.

## 5. The quests

| Name, giver | Tasks | Gift | What changes in the world |
|---|---|---|---|
| `semi`, Mirta (exists) | 3 seeds, then the heart. Never stored: it follows from `seeds_found` and `is_won` | the ending | the village dances |
| `rami`, Ambra | `Defeat(Mostro, 3)`, `Chain(3)`, `Talk` | Piuma di Falco: powers need 15 % less time to recharge | toucan, doves and small birds sing again; before, they are silent |
| `campana`, Toro | `Defeat(Troll, 2)`, `Talk` | Nodo di Quercia: +15 % Vita | the bell hangs in its frame, rings when the hero comes home, and warns before ambushes within 90 m of the village |
| `acque`, Iara | `Altars(3)` different ones, `Talk` | Conchiglia del Fiume: 5 flasks instead of 3 | the lights of all altars are twice as high and can be seen from afar |
| `ferri`, Zeno | `Defeat(Robot, 3)`, `Reach("luogo-cantiere")`, `Talk` | Cuore di Rame: +15 % Energia | a small light on every ladder; the generator of the Cantiere falls silent |
| `signori`, Mirta (item A12, when the bosses exist) | `Lords(3)` from `bosses_defeated`, `Talk`. Offered after the first seed | 160 experience | the village dances |

- 80 experience each, 40 for `passi`: together one to two levels. A gift is worth about two levels (8 % Vita per level).
- The numbers fit Facile: two spiders, two drones and one troll guard the seeds, so one ambush per quest is enough.
- `Chain(3)`: three different vines, one after the other, without the ground of the forest in between. Platforms are allowed. *Measured:* three ways of exactly three vines begin at the platform of the village, and each ends at a platform with a ladder.
- Several quests can be open; an event counts for all of them. The quest of the chosen hero does not exist, but its change of the world is there from the beginning (`is_settled`): with Ambra the birds sing, with Toro the bell hangs.
- `Defeat` shows the home of the family on the compass (Tana, Fangaia, Cantiere): ambushes there bring that family 5 to 8 times as often. New kinds count by `family()`.
- The altar of the village counts for Iara, who stands beside it: so the player sees at once what "fermarsi" means.

## 6. Data and logic: `crates/quests` (**new**, pure)

```ron
// assets/data/quests.ron
(name: "rami", giver: ambra, title: "incarico-rami", worth: 80, gift: Some("dono-piuma"), tasks: [
    (what: Defeat(mostro, 3), says: "incarico-rami-mostri"), (what: Chain(3), says: "incarico-rami-liane"), (what: Talk, says: "incarico-rami-torna")])
// assets/data/people.ron: the first scene whose conditions all hold is played
(id: ambra, away: 6.0, turn: -120.0, scenes: [
    (when: [Step("rami", 2)], says: ["dialogo-ambra-grazie-1", "dialogo-ambra-grazie-2"]),
    (when: [Step("rami", 1)], says: ["dialogo-ambra-liane"]),
    (when: [Step("rami", 0)], says: ["dialogo-ambra-mostri"]),
    (when: [Won], says: ["dialogo-ambra-fine"]),
    (when: [Done("rami")], says: ["dialogo-ambra-dopo"]),
    (when: [], says: ["dialogo-ambra-offerta-1", "dialogo-ambra-offerta-2", "dialogo-ambra-offerta-3"], answers: [
        (says: "risposta-accetto", does: Accept("rami")), (says: "risposta-dopo", then: ["dialogo-ambra-rinvio"])])])
```

| Function | Used by |
|---|---|
| `happen(&mut Progress, Event) -> Option<News>`; `Event {Talked, Climbed, Swung, Cast(u8), Defeated(Family), Chained(u8), Rested(usize), At(&str), Left}` | `ts_story` |
| `scene(&Progress, PersonId) -> &'static Scene`, `answer(&mut Progress, &Scene, u8) -> Reply` | `ts_story` |
| `open(&Progress)`, `followed(&Progress)`: quest, task, how many of how many | `ts_hud`, `ts_ui` |
| `goal(&Progress) -> Goal {None, Person, Ladder, Vine, Seed, Heart, Altars(u32), Place(&str)}` | `ts_hud` |
| `is_here(&Progress, PersonId)`: false for the chosen hero; `is_settled(&Progress, quest)`: finished, or the quest of the chosen hero | `ts_story`, `ts_audio` |

Conditions: `Step(quest, n)`, `Done(quest)`, `Seeds(n)` (at least), `Won`. Answers: nothing, `Accept(quest)`, `Finish(quest)`, each with more lines in `then`. Whoever reads a scene to its end causes `Talked`. `esc` names the answer of the key Esc; without it, it is the last one. Names of texts are checked while the data is read, as `Line` in `crates/story/src/tale.rs` does; `lint.rs` of `ts_i18n` gets the new first words (`dialogo-`, `risposta-`, `incarico-`, `dono-`). Scenes of Mirta in this order: `passi` steps 0 to 5 (at step 0 `esc` is "Va bene, salgo"), `signori` step 1, `Won`, `Seeds(3)`, `signori` step 0, `Seeds(2)`, `Seeds(1)`, `cerca`.

**Built differently (A12, 26 December):** in the first talk after the ending Mirta gives thanks for the Heart, whatever has become of the lords, and only then speaks of them
again (`JustWon`); with `Won` always before `signori` step 0 nobody would ever hear about the lords after the ending. New conditions: `JustWon`, `New(quest)`, `Lords(n)`,
`Lives(lord)`, `Fell(lord)`. Answers can have conditions too.

## 7. Dialogue on the screen

- **Start:** within `near.talk: 2.4` m (hero.ron) on foot and without a fight, `MainAction` is `Talk(id)` (order: LetGo, Grab, TakeSeed, Rekindle, **Talk**, Attack) and the prompt says "Parla con Mirta". A click on a person makes the hero run there; Invio then talks. A second click talks too.
- **Panel:** lower middle, 760 px of 1280, 40 px above the edge, ground and edges of `plate`. Left the symbol (64 px; Mirta: `Symbol::Seed`), then name in gold 22 px and role 15 px, the text 21 px at most 640 px wide (3 lines, 160 characters), below it the answers as `entry` rows. The whole text is there at once. In code: `Page::Talk`, drawn again when `Talk` changes, `Action::Answer(u8)` and `Action::Follow(..)`.
- **Keys:** Invio, Spazio or a click take the lit answer ("Avanti", "A presto" or a choice), arrows or W/S choose, Esc skips to the end of the scene and takes the answer `esc`. Nobody misses a gift with Esc, because the effects of the scene still happen.
- Hero and person turn to each other. The camera stays where it is (`ts_input` gives no orbit outside of `Running`); framing both is a wish to its owner (section 14).

## 8. Linfa, map, sheet, display

- **Linfa:** a new game has 0 of 3 flasks. Mirta, every altar and every finished quest fill them. `H`: one flask less, `Conditions.healing` 2 s at 0.20 per second (40 % of the life), effect and sound. Nothing happens with full life or while it still heals; with no flask `avviso-linfa-finita` is said once per visit to an altar.
- **Map:** one picture of 512 x 512, painted once per start of the program from `Realm` in slices of 3 ms after the forest is there: height and slope of `solids.ground`, a tint per place (**new** `assets/data/map.ron`), crowns as soft dots around upright thick `capsules()`, platforms from `floors()` as light circles, vines and ladders as fine dots. Above it nodes: hero as `Symbol::Arrow`, altars, places found with their names (others "Luogo sconosciuto"), people, the golden goal. North is up, as on the compass (x to the right, z down). No zoom, no mist, no fast travel: the whole forest with its ridge (308 m) fits at 1.8 px per metre. The page costs one image and about 25 nodes, and the game is paused. A click sends `Travel` and closes the page, and `Journey.route` is a dotted line (both from K0; until K2 is there a click does nothing).
- **Sheet:** left: level, experience, Vita, Energia, weapons, powers with `effect`, flasks. Right: quests with their task; Invio on one follows it (message `Follow`), and the gifts.
- `M` and `C` pause the game and open `Page::Map` or `Page::Sheet` without `Page::Pause` below it: M, C, Esc or Invio lead straight back (`go_back` ends the pause when it closes the last page). `FrameInput.panel` is only filled while the game runs, so `items::use_keys` reads both keys on the pages. Both are also entries of the pause menu.
- **Display:** a flask with its number and the key H right of the life at the lower left; the followed task in one line below the seeds at the upper left. New and finished quests are a note in the row `story`: `ts_hud` compares `errands` with what it saw last, as it does with `places_found`. Four new hints: talk, Linfa, map, sheet.

## 9. Sound and music (`crates/audio`, `audio.ron`)

- **Scores by place:** `mood()` gives `roam`; the player then looks for `roam-<landmark>` and falls back to `roam`. Data only: `roam-luogo-villaggio` (kalimba and flute, 96 beats), `-fangaia` (deep choir, slow drum), `-cantiere` (metal rattle, strict fifths), `-tana` (single low strings, long rests), `-ceiba` (choir, major). The music of the bosses, `capo`, comes with item E15 of `enemies.md`.
- **Voices:** five murmurs `voce-<person>` from the layer `Throat`, 3 takes each, 0.5 to 0.9 s, no words; one for every page of text. Music and forest step back (`is_told`).
- **New sounds:** `sorso`, `incarico`, `incarico-concluso`, `campana` (bell: `Strike` and `Tone`, 5 s).
- **Changes:** calls get `after: "rami"` (tucano, colomba, cinguettio, trillo), beds get `until: "ferri"` (generatore). `perform` asks `ts_quests::is_settled`.
- `late: true`: all of these. They are made on title and menu, at most 4 ms per picture, and need no `Loading`.

## 10. The saved game

One slot stays one slot. Version 3 of `Progress` has three fields more (`Settings` stays at version 1):

```json
"errands": [{"name": "passi", "step": 255, "count": 0}, {"name": "rami", "step": 1, "count": 2}], "follows": "rami", "sap": 2
```

- `SAVE_STEPS` gets `people_and_errands`: games in which somebody has played (`place` is there or `seconds_played` >= 1) get a finished `passi` and 3 flasks, others an empty list and 0; `follows` is null.
- `sound_progress()` drops unknown and double names, limits `step` to the tasks of the quest (or 255) and `sap` to 5. For `Altars` `count` holds one bit per altar.
- Sample `samples/v3` is written once (`cargo test -p ts_save --test versions -- --ignored`); the test with `TooNew { found: 3, known: 2 }` becomes 4 and 3.
- Every news of a quest writes `Keep`, so the game is saved after each step. **All parts of the full game put their fields into this one version 3.**

## 11. Changes for the integrator (item A0)

| Where | Name and fields | Writes | Reads |
|---|---|---|---|
| `ts_core::cast` | `PersonId {Mirta, Ambra, Toro, Iara, Zeno}` (`keyed!`), `hero() -> Option<HeroId>`, `From<HeroId>` | | all |
| `ts_core::progress` | `Errand {name: String, step: u8 (255 = finished), count: u32}`; `Progress.errands: Vec<Errand>`, `.follows: Option<String>`, `.sap: u8`; `errand(&str)`, `has_finished(&str)` | `ts_story` | `ts_hud`, `ts_ui`, `ts_audio`, `ts_rules` |
| `ts_contracts::flow` | `Phase::Talking` | `ts_story` | `ts_ui`, `ts_audio` |
| `::player` | `MainAction::Talk(PersonId)` | `ts_player` | `ts_story`, `ts_hud` |
| `::player` | `Intent.heal: bool`; `FrameInput.panel: Option<Panel>`, `Panel {Map, Sheet}` | `ts_input` | `ts_story`; `ts_ui` |
| `::story` **new** | component `Person {id: PersonId, does: Does}`, `Does {Stands, Talks, Dances}` with a `Transform` | `ts_story` | `ts_animation`, `ts_player`, `ts_hud`, `ts_ui` |
| `::story` | resource `Talk(Option<Speech>)`, `Speech {who: PersonId, text: &'static str, answers: Vec<&'static str>}` (names of texts, as in `Banner`) | `ts_story` | `ts_ui` |
| `::story` | messages `Answer(u8)` (255 = Esc) and `Follow(&'static str)` | `ts_ui` | `ts_story` |
| `::story` | resource `GoalAt(Option<Vec3>)`: the golden marker | `ts_hud` | `ts_ui` (map), `ts_player` (key *Viaggio*) |
| `::show` | `Sound::{Speech(PersonId), Sip, ErrandNew, ErrandDone, Bell}` | `ts_story` | `ts_audio` |
| `ts_rules`, `rules.ron` | `flask: (share: 0.40, seconds: 2.0, room: 3)`, `gifts: [("rami", Recharge(0.15)), ("campana", Life(0.15)), ("acque", Flasks(2)), ("ferri", Energy(0.15))]`; `boon(&Progress) -> Boon {life, energy, recharge, flasks}`, `life_of(&Progress)`, `energy_of(&Progress)`. `full_life` and `full_energy` stay for the choice of the hero and the tests | | the five places below |
| callers | `player/src/hero.rs` 40 and 41, `combat/src/harm.rs` 76, `powers/src/cast.rs` 50 (life and energy), 61 and 192 (`recharge`) | | |
| `ts_traversal` | `Near.talk: f32` in `tuning.rs`, 2.4 in `hero.ron` | | `ts_player` |
| `ts_app` hooks | `State.people: [{id, at}]`; errands and flasks come with `game`, `action` and `phase` by themselves | | e2e |
| `ui/src/look` | `Symbol::Talk` (speech bubble), `Symbol::Flask`; `keys::HEAL`, `MAP`, `SHEET` (shared with `ts_hud`) | | |
| Build | `crates/quests` with types and an empty list, root `Cargo.toml`, `PURE` in `xtask/src/deps.rs`; ts_quests knows only `ts_core` and `ts_i18n` | | |

Every new value gets its arm everywhere (`names()` in audio, `show_action`, `page_of`), so that all crates compile and the items of the first wave start together. The integrator lands E1 (enemies), C1 (picture), K0 (movement) and A0 in one go or one after the other: they change the same files, and version 3 is made once.

## 12. Items

| Id | Title and result | Owns | Min | Needs | Tests that stay |
|---|---|---|---|---|---|
| A0 | Ground: section 11 and version 3. Nothing visible; old games load | `core`, `contracts`, `save`, `rules`, `traversal/src/tuning.rs`, `app`, `xtask`, skeleton of `quests`, inert arms | 60 | - | v1, v2 and v3 load to the same game; a finished `campana` gives 15 % more life |
| A1 | Quests, scenes and all texts of `dialoghi.ftl` | `crates/quests`, `quests.ron`, `people.ron`, `crates/i18n`, `dialoghi.ftl` | 60 | A0 | 2000 random walks through events and answers: always a scene, every quest can be finished, also when the game was won in between; no line over 160 characters |
| A2 | Music by place, murmurs, bell, birds and generator by quest | `crates/audio`, `audio.ron` | 60 | A0 | existing wave test covers the new ones; each place has its score; birds only after `rami` |
| A3 | Mirta's model, at most 1 MB | `lib/heroes/mirta.mjs` and one entry each in `index.mjs` and `characters.json` (`spikes/s7-character/tools`), `assets/characters/mirta.glb`, `LICENSES.md` | 60 | H1 (picture), or without its folds if H1 is late | existing model checks, one picture seen with own eyes |
| A4 | People have bodies: stand, talk, dance, turn; Mirta loads at the menu, not before the title | `crates/animation`, `looks.ron` | 50 | A0 (A3 later: until then the body of Iara, smaller) | a `Person` gets a model and changes the clip with `does` |
| A5 | Keys H, M, C; run to a person, talk, do not walk through anybody | `crates/input`, `crates/player`, `hero.ron` | 55 | A0 | Talk only near, on foot, without a fight; a click on a person ends within 2 m of him |
| A6 | Page of the dialogue, sheet (C), entries in the pause menu and in the controls | `crates/ui`, `ui.ftl` | 60 | A0 | keys alone and pointer alone answer; Esc gives 255; C goes back to the running game |
| A7 | Map (M) | `crates/ui`, `map.ron` | 45 | A6 | a point of the world lies on the right pixel, north up; picture seen |
| A8 | Prompt, flask, task line, compass for all goals, notes, four hints, hints of the tutorial | `crates/hud`, `hud.ftl` | 60 | A0, A1 | every `Goal` leads to a point; a loaded game shows no old notes |
| A9 | People appear, talk, quests, Linfa, rewards | `crates/story`, `story.ron`, `story.ftl` | 60 | A0, A1 | without a window: talk, accept, defeat, return, gift; H heals 40 % and counts down; the ending works without talking to anybody |
| A10 | Bell and frame, lights on ladders, higher altar lights, dance | `crates/story/src/signs.rs`, `glow.rs` | 45 | A9 | after loading, the world shows what is finished; at most 3 more draw calls |
| A11 | Whole way: new game, tutorial, quest, save, Continua; guide; Italian read aloud | `bins/thespade/tests`, `e2e/play`, `GUIDA.md` | 50 | all but A12 | one new e2e step `village` after `hero`; the old steps still pass as they are |
| A12 | The three lords: quest, scenes, compass to the nearest arena whose lord lives | `crates/quests`, `quests.ron`, `people.ron`, `dialoghi.ftl` | 30 | A9, E10 | with two of three bits it leads to the third arena; the random walk of A1 passes with it. Landed only when the arenas are in `world.ron` |

Waves: **1** A0 (60 min); **2** A1, A2, A4, A5, A6 (60); **3** A3, A7, A8, A9 (60); **4** A10, A11, and A12 as soon as the first boss is there (50). About 3 h 50 min with five builders, 11.5 hours of work. One builder per crate, in the order of `movement-and-shipping.md` §11: `audio` A2, E15, K8; `ui` A6, A7, E14, K4; `hud` A8, E14, K5; `player` A5, K2; `input` A5, K3; `animation` A4, H2, K6, K7. Until A9 creates a `Person` nobody sees the rest, so the game stays playable after each item. If time runs short, this goes first: A10, scores by place in A2, crowns on the map.

## 13. What it costs

| Thing | Cost | Limit |
|---|---|---|
| Four people | 18 draw calls: 3 each, and 3 more for the shadow of the nearest two; 78 000 triangles; hidden beyond 45 m, posed every third picture beyond 20 m, own box instead of `NoFrustumCulling` | 60 calls for everything except the forest; no enemies in the village |
| Mirta | 1 MB after the title, 14 MB of memory | tab below 1.2 GB |
| Map | 1 MB of memory; 41 ms for the 262 144 heights (*measured* on the desktop while others worked), so about 30 slices in the browser | slices of 3 ms |
| Quests | a few comparisons per step, no allocation | 3 ms per step |
| Program | at most 0.15 MB packed | today 16.4 of 17 MB |

## 14. Risks, what others have to give, what is left out

| Risk | Way out, without asking |
|---|---|
| Shared ground: many crates get new values at once, and `player`, `input`, `animation` are wanted by other parts too | A0 lands alone and first, together with the contract changes of the other parts. If `player` is taken, people work with nearness and Invio only (one line in `action.rs`), without click and without push-out |
| Mirta looks cheap or her file is late | Body of Iara, 8 % smaller, in other colours; if that looks wrong too (above all when the player is Iara), Mirta is a voice from a small standing stone with the light of the altars (`glow.rs`): same scenes, no figure |
| The village gets slow, or the title comes later | First no shadows for people (6 calls less), then hidden beyond 30 m, then only the two nearest; sounds and Mirta are never part of `Loading` |

- **World:** keep `Places.start` with 8.5 m free and 11 m flat ground, a ladder within 20 m and a vine from its platform, at least 4 altars whose order never changes, the five `luogo-` names. If the forest grows: move `place` and `altar` of old games in the same step to version 3.
- **Enemies:** `family()` for every new kind, `bosses_defeated` and the three arenas as planned there; keep 25 m of peace around altars. For their simulation: a flask heals 40 % in 2 s, three between two altars (five with the shell). Optional: ambushes prefer the family that the followed quest asks for.
- **Movement:** `Control`, `Travel` and `Journey` as planned there. In `Phase::Talking` the camera may move beside the hero so that both are seen; without that it stays.
- **Picture:** 18 draw calls stay free in the village; M4 (light of the forest on clothes) and the dark spot under the feet treat `Person` like `Figure`; H1 before A3.
- **Left out:** walking villagers, trade and money, inventory, branching stories, spoken words, letters that appear one by one, zoom, mist and fast travel on the map, things to collect, a second slot. Each would cost more than an item and none is needed for a complete adventure.

## 15. Texts

`$nome` is the hero; keys are variables with the names of `Control::key()` (`$azione`, `$potere_uno`, `$potere_due`, `$cura`, `$schiva`; K0 of `movement-and-shipping.md`), and the page fills in all of them for every text. No word depends on whether the hero is a woman or a man. ` ¦ ` separates two entries on one line. File `assets/i18n/it/dialoghi.ftl` (**new**, last in `FILES`):

```ftl
dialogo-mirta-inizio-1 = Eccoti, { $nome }. Il bosco trattiene il respiro, lo senti? Il Cuore della Foresta batte sempre più piano.
dialogo-mirta-inizio-2 = Tre Semi Antichi lo tenevano in vita. Uno è finito nel fango dei Troll, uno tra le macchine del Cantiere, uno nelle tele della Tana.
dialogo-mirta-inizio-3 = Un Seme si fida di una mano sola: per questo parti tu, mentre gli altri della Compagnia delle Spade difendono il villaggio.
dialogo-mirta-inizio-4 = Prima, però, fammi vedere come ti muovi tra i rami. Sali sulla nostra piattaforma: la scala di liane pende dal tronco grande.
dialogo-mirta-scala = La scala di liane pende dal tronco grande. Un clic, e le mani faranno il resto.
dialogo-mirta-liana = Dalla piattaforma, un clic su una liana fiorita. Quando ti porta in avanti, premi { $azione } e lasciati andare.
dialogo-mirta-magia = Adesso la tua magia: { $potere_uno } per il primo superpotere, { $potere_due } per il secondo. Qui non fai male a nessuno.
dialogo-mirta-pronto = Ho visto abbastanza: le liane si fidano di te. Prendi questa.
dialogo-mirta-salta = Testa dura, come tutti nella Compagnia. Allora prendi almeno questa.
dialogo-mirta-linfa = È Linfa della Grande Ceiba. Quando le forze ti mancano, premi { $cura } e bevi. Ogni Altare riempie di nuovo le fiale.
dialogo-mirta-parti = Segui il segno dorato: porta al primo Seme. Ma ascolta anche i tuoi compagni, prima di partire: ognuno di loro ha un peso sul cuore.
dialogo-mirta-cerca = Il primo Seme dorme nella Fangaia. I Troll sono lenti, ma non farti chiudere in mezzo.
dialogo-mirta-un-seme = Un Seme è di nuovo in buone mani. Stanotte ho sentito le radici muoversi sotto i miei piedi.
dialogo-mirta-due-semi = Due Semi! Le foglie della Grande Ceiba hanno ripreso colore. Ne manca uno solo: niente fretta, la fretta fa rumore.
dialogo-mirta-tre-semi = Tre Semi, e li porti tutti tu. Corri alla Grande Ceiba e piantali tra le sue radici. Noi ascolteremo da qui.
dialogo-mirta-fine-1 = Lo senti? Batte di nuovo. Erano anni che non dormivo così bene. Grazie, { $nome }.
dialogo-mirta-fine-2 = Resta quanto vuoi: qui c'è sempre una zuppa calda, e una storia da finire.
dialogo-mirta-signori-1 = C'è dell'altro. Tre Signori si sono presi le terre più scure: il Mapinguari la Radura delle Ossa, il Colosso il Piazzale dei Ceppi, il Re il Trono di Fango.
dialogo-mirta-signori-2 = Nessuno ti obbliga: il Cuore si riaccende anche senza sfidarli. Ma finché restano lì, la foresta dormirà male.
dialogo-mirta-signori-rinvio = Saggia risposta. Torna quando la tua forza sarà cresciuta.
dialogo-mirta-signori-attesa = Un Signore non barcolla e non scappa. Guarda che cosa fa prima di colpire: lì c'è sempre un momento per te.
dialogo-mirta-signori-grazie = Tre Signori, e nessuno ha retto. Questa la racconteremo per cent'anni, e ogni volta saranno più alti.
dialogo-ambra-offerta-1 = Un attimo di silenzio… Ascolta. Qualche grillo, e poi più niente: nessuno canta.
dialogo-ambra-offerta-2 = I Mostri hanno teso le loro tele fin tra le chiome, e gli uccelli se ne sono andati. Senza i loro canti non so più da dove arriva il pericolo.
dialogo-ambra-offerta-3 = Scaccia tre Mostri, poi vola su tre liane di fila senza toccare terra. Gli uccelli devono vedere che lassù si può tornare.
dialogo-ambra-rinvio = Va bene. Il silenzio non scappa.
dialogo-ambra-mostri = I ragni saltano? Aspetta che atterrino: per un istante restano immobili.
dialogo-ambra-liane = I Mostri hanno capito. Adesso le liane: tre di fila. Le piattaforme vanno bene, la terra no.
dialogo-ambra-grazie-1 = Li senti? Il primo tucano dopo un mese! Fa un baccano terribile. È bellissimo.
dialogo-ambra-grazie-2 = Tieni questa piuma di falco: i tuoi superpoteri torneranno più in fretta.
dialogo-ambra-dopo = Se gli uccelli tacciono all'improvviso, fermati. È il loro modo di gridare. ¦ dialogo-ambra-fine = Domani ti sfido: da qui alla Grande Ceiba, solo liane. Chi tocca terra cucina.
dialogo-toro-offerta-1 = Guarda lì, { $nome }: la trave c'è, la corda c'è. La campana no.
dialogo-toro-offerta-2 = L'hanno presa i Troll, di notte. A loro piace il rumore, credo. Ma era lei ad avvisarci dei pericoli: da allora qui si dorme con un occhio solo.
dialogo-toro-offerta-3 = Io non posso lasciare il villaggio. Ferma due Troll: uno di loro l'avrà con sé.
dialogo-toro-rinvio = Quando vuoi. Io da qui non mi muovo.
dialogo-toro-troll = Prima di colpire, un Troll alza i pugni. È il momento di rotolare via con { $schiva }. Poi picchia forte.
dialogo-toro-grazie-1 = Senti come canta! È un po' ammaccata. Come me.
dialogo-toro-grazie-2 = Adesso nessuno ci coglie più di sorpresa. E questo è un nodo della mia quercia: ti farà la scorza più dura.
dialogo-toro-dopo = La campana suona ogni volta che torni a casa. L'ho chiesto io. ¦ dialogo-toro-fine = Ho pianto un pochino. Ma non dirlo agli altri.
dialogo-iara-offerta-1 = L'acqua ricorda tutto, { $nome }. Ricorda anche chi l'ha dimenticata.
dialogo-iara-offerta-2 = Gli Altari nacquero dalle sorgenti. Ora la loro luce è debole, perché nessuno si ferma più ad ascoltarli.
dialogo-iara-offerta-3 = Fermati a tre Altari diversi. Basta un momento: l'acqua riconosce chi sa aspettare.
dialogo-iara-rinvio = L'acqua ha pazienza. Anch'io.
dialogo-iara-altari = Cerca le luci verdi tra gli alberi. Ogni Altare ha una voce, e tre voci fanno un canto.
dialogo-iara-grazie-1 = Sì… adesso cantano insieme. Lo senti anche tu, sotto i piedi?
dialogo-iara-grazie-2 = Questa conchiglia contiene più Linfa di quanto sembri. Portala con te.
dialogo-iara-dopo = Quando non sai dove andare, segui l'acqua. Quando non sai chi sei, fermati accanto a lei. ¦ dialogo-iara-fine = Stamattina il fiume ha cambiato voce. Rideva.
dialogo-zeno-offerta-1 = Alt! Non tu: la vite. Stava per cadere di sotto.
dialogo-zeno-offerta-2 = Allora: ogni Robot ha un cuore di rame che gira da solo. Con tre di quelli accendo una luce su ogni scala della foresta.
dialogo-zeno-offerta-3 = Abbatti tre Robot, poi passa dal Cantiere d'Acciaio: voglio sapere se il loro generatore gira ancora.
dialogo-zeno-rinvio = Nessuna fretta. Io intanto litigo con questa molla.
dialogo-zeno-robot = I droni si tuffano sempre dritti. Un passo di lato, e sono tuoi. Elegante, no?
dialogo-zeno-cantiere = I cuori di rame ci sono! Manca solo un'occhiata al Cantiere d'Acciaio.
dialogo-zeno-grazie-1 = Gira ancora, dici? Non per molto: conosco la sua frequenza. Tre, due, uno… Silenzio!
dialogo-zeno-grazie-2 = Da oggi ogni scala di liane ha la sua lucina. E il rame avanzato è tuo: tiene in serbo un po' di energia.
dialogo-zeno-dopo = Le lucine ammiccano? È normale. Quasi sempre. ¦ dialogo-zeno-fine = Le macchine si sono fermate tutte insieme! Ne ho già in mente una che suona il flauto.
```

Short ones; `-x` continues the last full name (`incarico-passi-parla`). `%` stands right behind the number, as in the files of today.

```ftl
# dialoghi.ftl
risposta-avanti = Avanti ¦ risposta-ciao = A presto ¦ risposta-salgo = Va bene, salgo ¦ risposta-so-gia = So già cavarmela ¦ risposta-accetto = Ci penso io ¦ risposta-dopo = Più tardi
incarico-passi = Primi passi ¦ -parla = Parla con Mirta ¦ -sali = Sali sulla piattaforma ¦ -vola = Lanciati con una liana ¦ -tab = Usa il primo superpotere: { $potere_uno } ¦ -maiusc = Usa il secondo superpotere: { $potere_due } ¦ -torna = Torna da Mirta
incarico-semi = I tre Semi Antichi ¦ -trova = Trova i Semi Antichi: { $fatti } su { $tutti } ¦ -pianta = Pianta i Semi alla Grande Ceiba
incarico-rami = Voci tra i rami ¦ -mostri = Scaccia i Mostri: { $fatti } su { $tutti } ¦ -liane = Vola di liana in liana senza toccare terra: { $fatti } su { $tutti } ¦ -torna = Torna da Ambra
incarico-campana = La campana rubata ¦ -troll = Ferma i Troll: { $fatti } su { $tutti } ¦ -torna = Riporta la campana a Toro
incarico-acque = L'acqua ricorda ¦ -altari = Fermati agli Altari: { $fatti } su { $tutti } ¦ -torna = Torna da Iara
incarico-ferri = Cuori di rame ¦ -robot = Abbatti i Robot: { $fatti } su { $tutti } ¦ -cantiere = Raggiungi il Cantiere d'Acciaio ¦ -torna = Torna da Zeno
incarico-signori = I tre Signori ¦ -sfida = Sconfiggi i Signori della foresta: { $fatti } su { $tutti } ¦ -torna = Torna da Mirta
dono-piuma = Piuma di Falco ¦ -effetto = L'attesa dei superpoteri è più breve del { $parte }%. ¦ dono-nodo = Nodo di Quercia ¦ -effetto = Hai il { $parte }% di Vita in più.
dono-conchiglia = Conchiglia del Fiume ¦ -effetto = Porti con te { $fiale } fiale di Linfa in più. ¦ dono-cuore = Cuore di Rame ¦ -effetto = Hai il { $parte }% di Energia in più.
# gioco.ftl
persona-mirta = Mirta ¦ persona-mirta-ruolo = la Custode dei Semi ¦ tasto-h = H ¦ tasto-m = M ¦ tasto-c = C
# hud.ftl; impara-meta replaces the text of today, because the compass now shows more than seeds
invio-parla = Parla con { $nome } ¦ impara-parla = per parlare con chi ti sta davanti ¦ impara-linfa = per bere la Linfa e curarti ¦ impara-mappa = per aprire la mappa
impara-scheda = per vedere il tuo eroe e gli incarichi ¦ impara-meta = Segui il segno dorato in alto: ti porta alla prossima meta.
meta-scala = La scala di liane ¦ meta-liana = Una liana fiorita ¦ meta-altare = Un Altare ¦ nota-incarico = Nuovo incarico: { $titolo } ¦ nota-concluso = Incarico concluso: { $titolo } ¦ nota-dono = Hai ricevuto un dono: { $dono }
# story.ftl; the first two are the cases [no] and *[si] of avviso-altare
[no] L'Altare cura le tue ferite e riempie le fiale di Linfa. ¦ *[si] L'Altare cura le tue ferite, riempie le fiale di Linfa e salva la partita.
avviso-campana = Hai ritrovato la campana del villaggio! ¦ avviso-linfa-finita = Le fiale di Linfa sono vuote. Gli Altari le riempiono.
# ui.ftl
mappa-titolo = La mappa ¦ mappa-tu = Sei qui ¦ mappa-ignoto = Luogo sconosciuto ¦ pausa-mappa = Mappa ¦ pausa-scheda = Eroe e incarichi ¦ aiuto-salta = Salta
scheda-titolo = Il tuo eroe ¦ scheda-livello = Livello { $livello } ¦ scheda-esperienza = Esperienza: { $ora } su { $tutta } ¦ scheda-linfa = Fiale di Linfa: { $piene } su { $tutte }
scheda-incarichi = Incarichi ¦ scheda-seguito = Indicato dalla bussola ¦ scheda-doni = Doni ¦ scheda-senza-doni = Ancora nessun dono: al villaggio qualcuno ha bisogno di te.
comando-linfa = Bevi la Linfa e cura le ferite ¦ comando-mappa = Apri la mappa o la scheda dell'eroe
```
