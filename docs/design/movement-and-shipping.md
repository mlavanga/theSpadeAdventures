# Movement, keys, comfort, shipping (rest of M3, M6 without the picture)

Crates: `nav`, `player`, `traversal`, `input`, `camera`, `animation`, `app`, `net`, `save`, `bins/thespade-server`, `xtask`, `e2e`, `web`; parts of `ui`, `hud`, `audio`.
*Measured* and *tried* mean: today, on this laptop, while others worked; so these numbers are indicative.

## 1. In short

- One click on the map, on the compass or on a far place, and the hero runs there by himself, over ladders and chains of vines if that is better.
- Every key can be changed; prompts and hints show the new one at once.
- He starts, stops and turns with weight, steps while turning on the spot, and has his hands and feet on the rungs of a ladder.
- Calm view, large texts, three separate volumes, signs with a shape besides their colour.
- A lost graphics context, a server that is gone and a full disk cost nothing and are explained in Italian.
- **A real fault found today:** the desktop program in the Linux package starts on hardly any other Linux. It asks for `GLIBC_2.43`; Debian 13 has 2.41
  and its loader refuses (*tried*, with `dist/TheSpade-linux` of 09:36). The cure is tried in small (§8), and since 14:30 somebody is putting it into `xtask` for the base game. K10 builds on that.

## 2. Decisions

| # | Decision | Reason |
|---|---|---|
| D1 | A coarse map above the search of today: squares of 8 m, looked at a few per step | Nothing to bake, so it can never be older than the world |
| D2 | A square is **one `u64`**: a bit per metre where a body can stand; the largest patch counts; two squares join where their patches touch | Straight lines between middles hit a trunk every third time: 280 m of open forest opened 202 squares that way, 37 with patches (*measured*) |
| D3 | Every leg is run by the machinery that exists (`Goal::Place`, `Goal::Vine`, `lets_go_for_goal`, `Ways::find`) | It is tested for every vine in both directions |
| D4 | Time in the trees counts 0.75 (`hero.ron`) | A chain of swings makes about 4.4 m/s, running 6 m/s. So who is up stays up, and nobody climbs up for a short way |
| D5 | One changeable key per control. The second keys of today (Q, E, arrows, Invio on the number block, P) stay until somebody needs them elsewhere | One cap per prompt, one row per control |
| D6 | A chosen key that is taken **swaps** with the other control. Menus always obey arrows, Invio, Esc, and Esc always pauses | Nobody can lock himself out, no question is needed |
| D7 | A key is stored with its DOM code **and with what it writes** | On an Italian keyboard the code `Semicolon` writes "ò", and the browser tells that only when the key is pressed |
| D8 | One switch *Visuale calma* instead of five | Nobody wants to tune five sliders to feel well |
| D9 | Large texts are one step (1.25), not a scale | Two sizes can be checked on every page, ten cannot |
| D10 | Signs get shapes for everybody, no option for colour-blind players | Better for all, and nothing to switch on |
| D11 | A lost context reloads the page and goes on by itself | WebGL gives nothing back, and the browser has compiled programs in its cache |
| D12 | HTTPS is built last, and only if the WebGPU bundle (`G1` in `picture.md`) is built | §9: alone it gives the player nothing but a warning page |

## 3. Changes for the integrator (item K0, in one step with A0, E1 and C1 of the other designs)

**`crates/core`**

| Where | Change | Writes | Reads |
|---|---|---|---|
| new `controls.rs`, `keyed!` | `Control`: `Avanti, Indietro, Sinistra, Destra, Azione, PotereUno, PotereDue, Schiva, ArmaUno, ArmaDue, Cura, Viaggio, Mappa, Scheda, Pausa, Schermo` (keys `avanti`, `potere_uno` ...); `usual(self) -> &'static [&'static str]`: DOM codes, the first is shown and can be changed | – | `ts_input`, `ts_ui`, `ts_hud` |
| `controls.rs` | `struct Bound { code: String, label: String }`, both `serde` | `ts_ui` | the same |
| `progress.rs`, `Settings` | `keys: BTreeMap<String, Bound>` (only what differs, by `Control::key()`; unknown names do no harm), `music`, `ambience`, `effects: f32 = 1.0`, `is_calm: bool`, `has_large_texts: bool` | `ts_ui` | `ts_input`, `ts_hud`, `ts_audio`, `ts_camera` |
| `controls.rs`, `impl Settings` | `code_of(Control) -> &str`; `control_of(&str) -> Option<Control>`: chosen keys first, then usual ones that nobody has chosen; `bind(Control, Bound)` with the swap of D6 | | |

Usual new keys: `Cura` H, `Mappa` M, `Scheda` C (as in `adventure.md`), `Viaggio` G. `Settings` has `#[serde(default)]`: old settings load without a step.
The new fields need a line in `ts_net::on_top`, a clamp in `ts_save::sound_settings`, `config/thespade.example.toml` and its test (`settings.keys` joins the exceptions).
The saved game itself gets **no** new field from this part.

**`crates/contracts`**

| Where | Change | Writes | Reads |
|---|---|---|---|
| `player.rs`, `Intent` | `travel: bool`: the key *Viaggio* went down (the way to `GoalAt` of `adventure.md`) | `ts_input` | `ts_player` |
| `player.rs` | `#[derive(Message)] struct Travel(pub Vec3)` | `ts_hud` (compass), `ts_ui` (map) | `ts_player` |
| `player.rs` | `#[derive(Resource, Default)] struct Journey { to: Option<Vec3>, metres: f32, route: Vec<Vec3>, is_looking: bool }` | `ts_player` | `ts_hud`, `ts_ui` (map) |
| `session.rs` | `#[derive(Resource, Default)] struct Listening(pub Option<Control>)`: the next key belongs to this control | `ts_ui` | `ts_input` |
| `session.rs` | `#[derive(Message)] struct KeyHeard { code: String, label: String }` | `ts_input` | `ts_ui` |
| `session.rs`, `Saving` | `Failed(Cause)` instead of `Failed`; `enum Cause { Server, Full, Other }` | `ts_net` | `ts_hud`, `ts_ui`, hooks |
| `session.rs` | `#[derive(Resource, Default)] struct Resume(pub bool)`: the page has reloaded itself after a fault | `ts_app` | `ts_ui` |
| `realm.rs`, `Vine` | `rungs: Option<Rungs>`, `struct Rungs { aside: Vec3, step: f32, half: f32 }` (rung `i` hangs `i * step` below the anchor); `beam: Option<[Vec3; 2]>`; set by `with_rungs`, `with_beam`, so that `Vine::ladder` stays | `ts_world` | `ts_animation`; `ts_camera` |

`crates/routes`: `Ladder::STEP = 0.42`, `Ladder::HALF = 0.21`, `Ladder::beam()`. `flora/src/vine.rs`, `flora/src/props.rs` and `world/src/lib.rs` use them. So the beam is described
once (backlog) and the hands know where the rungs are. Everything new is written and read by nobody after K0: the game stays as it was.

## 4. Far ways (K1, K2)

New `crates/nav/src/far.rs`, pure:

| Piece | What it is |
|---|---|
| `Atlas::new(&Solids, Shape, Vec<Link>, Rates)` | 125 x 125 squares for 1 km = 125 KB. Every platform (`Floor`) is a node of its own; two that touch at the same height are joined |
| `Link { from, to, by: usize, seconds }` | One vine in one direction, or a ladder up or down. `ts_player` makes them from `Vines`, both ways |
| `prepare(&mut self, &Ways, &Solids, squares) -> bool` | Looks at the next squares, those around the start first. True when all are known |
| `ask(from, to)`, `go_on(&mut self, &Ways, &Solids, squares) -> Option<Answer>` | A* over squares and links, cost in seconds. `Answer::Way(Vec<Leg>)`, or `Answer::Near(..)` to the nearest place that can be reached |
| `Leg { to: Vec3, by: Option<usize> }` | Run there, or take this vine |
| `close(from, to)` | This join is wrong, look again |

*Measured* for 1 km with 12 700 trunks (release build, native): `Ways::new` 9 ms; one square 0.1 ms; all of them 1.5 s, so perhaps 4 s in the browser. A way around a wall 700 m long opened
5 800 squares. Therefore `prepare` runs in `FixedUpdate` in every state from the title on: 3 squares per step in the menus, 1 while the game runs, and 4 for a question that waits, which looks at its own
squares first (280 m: about 110 squares, half a second). While he waits he already runs with the way of today, so a click is never answered late. Later a search needs only a few steps.

In `ts_player` (new `journey.rs`; `Paths` gets the atlas, `Motion` the list of legs):

- A click in the picture reaches 90 m as today (`pointer.reach`). Farther goals come from the compass, the key *Viaggio* and the map.
- `Travel`, `Intent.travel` and a click whose place is farther than 36 m or on another platform ask the atlas. The next goal is the farthest corner of the way within 36 m; the search of today runs there.
  A leg with `by` becomes the vine goal of today: run, wait for the best moment, leap, let go. Then the next leg, so a chain of vines works.
- He goes on until he is there, or until a click, a key, a dodge, a wound, or an enemy that has seen him within 20 m. Then control comes back in the same step and the display says why.
- 3 s without getting nearer: `close` this join and ask again. After five times he stops and says "Di qui non si passa."
- `hero.ron`: `journey: (vines: 0.75, swing: 5.0, looks: (menu: 3, game: 1, asked: 4), alone: 20.0, stuck: 3.0)`; `run.start` 41 -> 30 and `run.stop` 52 -> 40 (0.2 s to full speed; the tests of every vine decide).
- `hero::count_time` also brings `Game.place` (last firm place), `life` and `energy` up to date once a second. Today only `Keep` does it, so a closed tab loses the place.

Texts: `viaggio-cerca = Cerco la strada…`, `viaggio-verso = In viaggio · { $metri } m`, `viaggio-interrotto = Viaggio interrotto: nemici vicini.`, `viaggio-fermo = Di qui non si passa.`
The last two are `Banner`s in `gioco.ftl` (K2), the first two a line below the compass in `hud.ftl` (K5).

Costs against the limits (estimates): at most 1 ms of the 3 ms per step while a question waits, no draw call, 125 KB of memory, less than 0.1 MB of program for this whole part (16.4 of 17 MB are used).

## 5. Keys (K3, K4, K5)

- `ts_input/keys.rs`: the table of 23 keys becomes a table of all keys that may be chosen (about 75: letters, digits, signs, number block, arrows, Tab, Maiusc, Spazio, Invio, Canc, Ins, Fine ...), code and `KeyCode`.
  Not offered: Esc, F1 to F12, Ctrl, Meta, Alt. The `Mapper` gets a small array key -> `Control`, filled again when `Options` changes; `dom.rs` keeps a copy in its `thread_local`, because it decides
  outside the game what the browser may not have. Only keys in use are taken from the browser; everything with Ctrl or Meta stays with it, as today.
- `Listening` is set: the next key gives `KeyHeard` and nothing else. `label` is what the key writes, in capitals; for keys that write nothing the interface has a name (`tasto-...`).
- `look`: a cap carries `Cap(Control)`; one system writes all caps again when `Options` changes. `keys::ENTER`, `POWERS`, `WEAPONS` become controls. Texts with a key inside
  (`consiglio-slancio`, `consiglio-armi`, `consiglio-schivata`, `titolo-inizio`, `opzione-schermo-nota`, tutorial of the adventure) get `{ $tasto }` and go through `ts_i18n::fill`.
- Options in four sections, chosen in the first row like a value: **Gioco** (difficoltà, visuale calma, testi, mostra di nuovo i consigli), **Immagine** (qualità, priorità, tremolio, schermo intero),
  **Suono** (volume, musica, foresta, effetti), **Tasti** (16 rows in two columns, "Ripristina i tasti"). At most six high rows per page as today.
- Texts: `tasti-scegli = Premi il nuovo tasto. Esc annulla.`, `tasti-scambiati = I due comandi si sono scambiati i tasti.`, `tasti-occupato = Questo tasto serve al browser o al sistema: scegline un altro.`

## 6. Finer movement (K6, K7)

What the films of round 2 show (`artifacts/B/round-2/films/chrome-films`), picture by picture:

| Film, picture | What one sees | Cause in the code | Change |
|---|---|---|---|
| corsa 1–3 | Full stride 0.1 s after the click, trunk upright | 41 m/s² means 0.15 s; `gait.rs` knows no start | First step longer, trunk 12° ahead for 0.3 s, led by `push`; `run.start` 30 |
| corsa 25–26 | A quarter turn within one picture, as on a turntable | Everything turns with 14 rad/s at once | Hips first, chest 80 ms and head 140 ms later; the outer foot is planted for 0.12 s; above 100° a short check of the step |
| corsa, all | Hammer and arms stay glued to the chest | `carry.swing: 0.03`, `both` | Swing 0.09 with the step, the head of the weapon comes 60 ms later |
| giro 1–13 | He turns on the spot without a step (a picture only every 0.4 s, but the code says the same) | `stand()` looks at the speed, not at `now.turning` | Feet stay until the hips are 40° off, then one after the other in 0.25 s |
| scala 11–19 | He climbs one line in the middle, hand over hand; the rungs play no part | `climb()` knows only a rope | Hands 0.21 m to the sides **on** rungs (every 0.42 m), feet on rungs; what holds does not slide |
| scala 9 | The hammer floats beside him while both hands hold the ladder | The weapon blends to the back too late | It goes to the back when a vine or ladder is the goal and nearer than 2.5 m |
| scala 20–22 | He rises through the hatch in the same pose, as if there were no edge | No way of getting off | Last metre: hands on the planks, one knee, up, 0.35 s |
| volo 11–15 | In the leap he hangs in the air like somebody who stands; arms rise just before the vine | `vine.reach: 3.0`, both hands hold the hammer | Reach from 5.5 m, weapon away at take-off, knees up at the top of the arc |
| volo 21–23 | Lands and runs on without giving way | `dip` 0.16 at speed | One deep step, arms drop for 80 ms; from 5 m on a hand touches the ground |
| corsa 42–45, giro 6–9 | Trunk covers him for 0.3 s; the beam covers his face | Camera | K8 |

All numbers go to `looks.ron` (`gait`, `climb`, new `turn`, `land`). No new clips: 43 CC0 clips are there, and `Roll` and `Jump_Land` serve for falls. Zeno's crossbow gets 10 cm more distance
from his neck (backlog). Moving hair belongs to `H1`, `H2` of `picture.md`.

## 7. Comfort (K4, K5, K8)

- **Visuale calma** (`is_calm`): lens never widens (today 11°), no shake, camera turns at most 0.8 rad/s instead of 1.45, hardly looks ahead on vines, stands still in the title, and the red edge does not pulse.
  Everything in `camera.ron` under `calm:`; one place in `Rig::step` chooses between the two sets.
- **Large texts:** `UiScale` x 1.25 while the game runs, because the display has room at its edges; on pages `words()` and `strong()` below 18 px carry `Small`, and one system enlarges them by 1.2.
- **Volumes:** `ts_audio` already sorts every voice into `Effects`, `Forest`, `Music` (`voices.rs`, `levels`). Each level is multiplied by the square of its setting, `volume` stays above all three.
- **Signs without colour:** seeds found are full with a tick, missing ones an outline (today only gold or grey); the weapon in hand gets a bar below its slot; a power without enough Energia shows a crossed bolt;
  life and energy get a heart and a bolt in front. Saving, target and place already differ in shape.
- Camera (backlog): in a fight and at a seed a trunk may hide him 0.3 s instead of 0.65, then the camera goes around faster; it makes way for a drone; at a ladder it stands on the side away from the beam.

## 8. Shipping (K10, K12)

**The C library.** Only eight functions ask for the new version: `acosf acoshf asinf atan2f coshf log10f sinhf` (2.43) and `hypotf` (2.35). `xtask/package/glibc.s` leads whoever calls one of them
to its first version (`.symver`), through a **hidden** symbol: without `.hidden` the program calls itself for ever (*tried*). The file is made with `cc -c`, and the game for Linux on x86_64 is built with
`cargo rustc --release -p thespade --bin thespade -- -Clink-arg=<that file>`: only the last crate is linked anew.
*Tried* with a small Rust program, the pinned compiler, thin LTO and its own `lld`: without the file Debian 13 refuses it, with the file it runs there with the same results, and the newest version it asks for is 2.34.
So Ubuntu 22.04, Debian 12 and everything newer should start the game. No `unsafe`, no crate, no container is needed for building.

| System | First start | What is checked here | What only a real computer shows |
|---|---|---|---|
| Linux | `TheSpade-linux.tar.gz` keeps the right to run | `xtask/src/linux.rs` (being written, like `windows.rs`): reads the program and fails above 2.35 (weak ones do not count) or with an unknown library. New: unpacked into an empty folder with an empty HOME it runs 20 s on the invisible screen. `ldd` of Debian 13, in the container image `python:3.12-slim` that is on this disk (`podman run --network=none`) | Another graphics driver |
| Windows | `TheSpade-windows.zip`; "Estrai tutto"; SmartScreen: *Ulteriori informazioni*, *Esegui comunque*; firewall for the server | Built with mingw; imports and no console (`windows.rs`, exists) | Everything visible: list below |
| macOS | *Impostazioni*, *Privacy e sicurezza*, *Apri comunque* | Only types (`cargo xtask platforms`): there is no linker for macOS here | It must be built on a Mac with `cargo xtask dist`, or by the CI. Until then a Mac plays in the browser |

`cargo xtask dist --archive` packs with the tools of the system (`tar`, `zip`). `LEGGIMI.txt` says "un Linux dal 2022 in poi" instead of the lines about GLIBC, and gains "La finestra è più grande dello schermo: premi F" (backlog).
`README.md` gets a list of five minutes for each real computer: unpack, double click, title, new game, 2 minutes of play, close, *Continua*, server, second device. The result says *played*, *built* or *checked*.
`cargo xtask e2e` starts through `tools/invisible.sh` by itself, except for timing (backlog).

## 9. HTTPS (K11): how, and whether it is worth it

| Question | Answer |
|---|---|
| Crates | `axum-server` 0.9.2 (rustls, no provider), `rustls` 0.23, `rcgen` 0.14, with `ring`: declared in the root `Cargo.toml` and in `Cargo.lock` already, only an empty spike lists them. Licences MIT, Apache-2.0 and **ISC**: its text joins `xtask/package/licences` |
| Effort | 60 minutes: `src/tls.rs`, certificate for `localhost`, the name and the addresses of this computer, one year, kept beside the saved game, made again when an address changes; port 8443; `tls = "auto" / "off" / "files"` |
| What a player sees | Once per device: "La connessione non è privata", *Avanzate*, *Procedi*. Only the window of the server and the guide name this address; the http page never leads there |
| What it brings | WebGPU for other devices. Sound, saving and full screen work without it. Installing as an app does not work with such a certificate (from memory) |
| What it costs | Chromium keeps no files that came with an untrusted certificate (from memory, K11 checks it): every start would be one with an empty cache, 12.4 s instead of 5.9 s on this laptop |
| Worth it? | **No for the game as it is.** Yes with the WebGPU bundle, which `picture.md` puts last as well |

## 10. When something goes wrong (K9)

| Case | Today | New |
|---|---|---|
| Graphics context lost | Page "Il gioco si è fermato", button Ricarica; level and seeds are stored, the place since the last altar or *Salva* is lost | `boot.js` shows "Riprendo la partita…" and reloads with `?ripresa=1`. `pagehide` stores the game (`hurry()` exists), `Resume` opens it without the menu. A second loss within five minutes shows the page of today. Desktop: save, then the notice of today |
| Hidden tab, other window | Pause and save | Nothing to do |
| Server gone | "Salvataggio non riuscito", tries again after 2 to 30 s | `Cause::Server`: "Il server non risponde. Continua pure: riprovo da solo." A small sign stays until it has worked |
| Disk full | The same words | `StoreError::Full` from SQLite's *disk full* and `ErrorKind::StorageFull`; the server answers 507 `{"error":"full"}`; "Il disco è pieno. Libera un po' di spazio: riprovo da solo." The older game stays whole |
| Damaged game, game of a newer version, graphics card without WebGL, slow start | Texts exist | Only the missing test from the damaged file to the words in the menu |

## 11. Items

After each of them the game starts, plays and saves, and a game of today loads. Everybody runs `clippy`, `cargo test` and `fmt` of his crates; listed are only the tests that find real faults.

| Id | Title | Owns | Min | Needs | A player notices · the test that proves it |
|---|---|---|---|---|---|
| K0 | Ground | `core`, `contracts`, few lines in `net`, `save`, `routes`, `flora`, `world`, `config`, and where `Saving::Failed` is matched | 45 | – (one step with A0, E1, C1) | Nothing · old settings load, `bind` swaps, a game of today loads |
| K1 | The far map | `crates/nav` | 60 | – | Nothing yet · out of a horseshoe 700 m long; a goal four vines away names them in order; same way for any number of squares per step; every leg is run with the real `Mover`; prints what `find` costs for six pursuers (backlog) |
| K2 | The hero travels | `crates/player`, `crates/traversal`, `hero.ron`, two lines in `gioco.ftl`, new `bins/thespade/tests/journey.rs` | 60 | K0, K1, A5 | A far click is enough · in the real forest without a window: from the start to each seed with one `Travel`, no wound by falling; an enemy ends it in the same step; place in `Game` at most 1 s old |
| K3 | Any key | `crates/input` | 55 | K0, A5 | – · each control moved to another key acts, the old one is dead and goes back to the browser; Ctrl, F keys and Esc cannot be taken; listening does nothing else |
| K4 | Options and their page of keys | `crates/ui` with `look`, `ui.ftl`, `gioco.ftl` | 60 | K0, K3, A7, E14 | Sections, keys, calm, large texts; with `Resume` the saved game opens at once · one key changed with keys alone and with the pointer alone; no page leaves 1280 x 720 with large texts; damaged and newer game up to the words |
| K5 | Living prompts | `crates/hud`, `hud.ftl` | 50 | K4, A8, E14 | Prompts show the new key; three causes of a failed save in words; a click on the compass sets out (its board gets a `Button`, so `ts_input` keeps the click from the forest) · all caps right one frame after a change; click gives `Travel`; every state of a sign differs in shape |
| K6 | Weight on the ground, hands on the rungs | `crates/animation`, `looks.ron` | 60 | K0, A4 | Starts, stops, turns, ladders · a full turn on the spot: one foot always rests within 2 cm; hands and feet within 2 cm of a rung for all four heroes; films `corsa`, `giro`, `scala` seen |
| K7 | Weight in the air | the same | 50 | K6 | Leap, catch, landing · arms are up 0.25 s before the catch, no weapon in a hand that holds; crossbow 8 cm from the neck; film `volo` seen |
| K8 | Calm view, three volumes | `crates/camera`, `camera.ron`, `crates/audio` | 55 | K0, A2, E14, E15 | Less movement, music alone can be silent · calm: lens constant and turn at most 0.8 rad/s over 20 minutes; hidden in a fight at most 0.35 s and not more jumps than today; music 0 leaves the effects as loud as before |
| K9 | Nothing gets lost | `crates/net`, `crates/save`, `bins/thespade-server`, `crates/app`, `web` | 60 | K0, K2 | §10 · `boot.js`: the first loss reloads, a second one within five minutes shows the page; server killed and started again: the game arrives; a database that may not grow (`max_page_count`) gives 507 and keeps the old game; the fixed wait of 200 ms goes (backlog) |
| K10 | Packages that start | `xtask`, `.github`, `README.md`, `e2e/tools` | 50 | the cure for the C library, which is under way | The game starts on other Linux systems; one file to pass on · the finished program asks for at most 2.35 and `ldd` of Debian 13 accepts it; unpacked with an empty HOME it runs 20 s and writes no error; the archive keeps the right to run |
| K11 | HTTPS | `bins/thespade-server`, `config`, licence text, `leggimi.txt` | 60 | K9, G1 | Address with https · a client that trusts the certificate reads the page; made again after a new address; Chrome reports a secure page; http unchanged |
| K12 | The whole way | `bins/thespade/tests`, `e2e/play`, `GUIDA.md` | 45 | all but K11 | Guide with travelling, keys, comfort · all eleven ladders with the beam in view (backlog); e2e steps `viaggio`, `tasti`, `ripresa` (context taken away with `WEBGL_lose_context`: 20 s later he stands within 8 m of the same place); films again; how long the models take to load, measured once (backlog) |

About 12 hours of one builder, 11 without K11. Longest chain: K0, K3, K4, K5, K12 = 4¼ hours.

| Wave | At the same time | Beside the other parts |
|---|---|---|
| 1 | K0, K1, K10 | K0 is one step of the integrator together with A0, E1, C1 |
| 2 | K3, K6 | after A4, A5 |
| 3 | K2, K7, K8 | after E14, E15, A2 |
| 4 | K4, K9 | after A7 |
| 5 | K5, then K12 | after A8 |

Order inside a crate that several want: `input` A5, K3 · `player` A5, K2 · `ui` A6, A7, E14, K4 · `hud` A8, E14, K5 · `animation` A4, K6, K7 · `audio` A2, E15, K8 · `camera` E14, K8 · `save` K0 (with A0, E1), K9.
If time runs short, this goes first: K11, K7, the shapes in K5, the drone in K8. K10, K2, K3 and K4 stay.

## 12. The three largest risks, and the way out that is taken without asking

1. **He gets stuck on a long way**, because the coarse map says "open" and the real ground "closed". `close` and a new search repair it by themselves. If the three seeds are not reached safely after 60 minutes,
   the atlas keeps only the ground and the ladders, and vines are taken one at a time as today. A click on the compass then still works.
2. **`ui`, `hud`, `player`, `input` and `animation` are wanted by three parts.** The order above decides. If a part before us is late, we do not wait: K3, K6 and K8 work with the state of that hour, and the late part builds on it.
   K4 falls back to one more page *Tasti* in the pause menu and leaves the sections out.
3. **Windows, macOS and other Linux systems cannot be tried here.** The loader check, the list of imports and the short list for the owner's computers are all we can do. Whatever does not start there plays in the
   browser from the server, which already runs with older libraries (its newest one that counts is 2.34). Nothing is called *played* that was only built.

## 13. Left out, and why

- **Gamepad:** a third set of prompts and a pointer without a mouse; the owner asked for keyboard and pointer.
- **Several keys per control, profiles, mouse buttons to choose:** D5. **Camera that turns at the edge of the screen:** it fights with the camera that follows.
- **Bringing the graphics device back inside the running program** (`RenderErrorPolicy::Recover` exists): every shader, pool and list of ours would have to be made again, and no test here can prove it.
- **Service worker, installable app, a copy of the saved game in the browser:** the first two do not exist over http, the third would make two truths about one game.
- **Signed programs for Windows and macOS:** they cost money and a registered name. **Icon in the task bar on Wayland** (backlog): only an installed starter can give it, and the game installs nothing.
- **Jumping to a place at once:** he runs there himself; that is the game. **Firefox at 8.7 s for the second start** (backlog): the page already lets the browser keep the compiled program, the rest is Firefox.
- **A baked map of ways:** it saves 90 s of quiet work in the background and could be older than the world.

## 14. What this part needs from the others

- **World:** the solids, platforms and vines of the **whole** world are in `Realm` and `Vines` from the title on; only meshes may come and go. Whatever nobody can walk through (deep water, cliffs, walls of roots) must be
  in `Solids`, so that `Ground::level` says no; water deeper than 1 m counts as such. Bridges are `Floor`s or a new kind that `Ground` knows. Every platform keeps a ladder or a vine both ways. `Vine.rungs` and `Vine.beam` are filled in.
- **Picture:** `G1` decides about K11. The braids are theirs. `Ultra` gets into the section *Immagine*, whoever is first.
- **Enemies:** "has seen the hero" can be read from outside (their mood or `Target`), for the end of a journey. E14 puts the distance for bosses into `camera.ron`, not into code.
- **Adventure:** `GoalAt` as designed; the map sends `Travel` on a click and closes, and draws `Journey.route`; every text with a key inside uses `{ $tasto }`; hints of the tutorial show `Cap(Control)`.
- **Integrator:** K0 in one commit with the other ground items, and `spikes/` goes when nobody builds any more (backlog), except `s7-character/tools`.
