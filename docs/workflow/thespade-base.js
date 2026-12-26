export const meta = {
  name: 'thespade-base',
  description: 'TheSpade Adventures: build the parts of the base game side by side, with one independent review and one repair each',
  whenToUse: 'Stage B1 of plan/videogame_plan.md section 0.5, when crates/core, collision, rules and contracts are in place. args: { only: ["ui"], extra: { ui: "note" }, hours: 2 }',
  phases: [
    { title: 'Build', detail: 'one owner per part' },
    { title: 'Review', detail: 'one independent review per part' },
    { title: 'Repair', detail: 'the owner repairs what blocks the game' },
  ],
}

const cfg = Object.assign({ maxParallel: 6, hours: 2, only: null, extra: {} }, args || {})
const MAX = { effort: 'max' } // the model is inherited from the session, which must be Opus

const RULES = [
  'You build one part of TheSpade Adventures: a third-person adventure in Italian, set in a giant forest that is crossed on vines, ' +
  'for the browser (WebGL2) and native.',
  'Read these first: CLAUDE.md (rules, obey them), crates/contracts/src/*.rs (how the parts work together and who writes what), ' +
  'crates/collision/src, crates/core/src and crates/rules/src (difficulty, levels), then plan/videogame_plan.md: section 0 and the sections that your brief names.',
  'The plan describes the full game. You build the base game of section 0: smaller but complete, ready on 24 December at 18:00. Where the ' +
  'brief and the plan differ, the brief wins.',
  'A BASE, NOT A THROW-AWAY VERSION. The full game is built on your code. Simplify by number and by data, never by a shortcut that somebody would ' +
  'have to tear out later: content comes from assets/data, lists grow by one entry, nothing assumes one area, its size or three enemies. ' +
  'The head comment of your main crate says in two or three lines how to add the next one (enemy, power, place, screen, sound ...).',
  'PLATFORMS. The game has to run in Chrome, Edge, Brave, Firefox and Safari from 16.4 on Windows, macOS and Linux, and as a desktop program on these three ' +
  'systems. So: nothing that only Unix knows, no shell, no fixed path separators, file names in lower case, keys by position (KeyCode), WebGL2 as the ' +
  'only graphics in the browser, no assumption about the graphics chip, the size or the density of the screen. Only Linux can be tried here: say what you could not try.',
  'SPEED IN THE BROWSER. Everything runs on one thread. The engine alone takes 5 to 6 ms of each 16.7 ms, and every draw call costs 6 to 9 microseconds more. ' +
  'So merge meshes, share materials, keep the number of entities that are drawn small, and allocate nothing per frame.',
  'TIME. Note the time when you begin (`date`) and hand over after at most ' + cfg.hours + ' hours. First make a simple version of everything in the ' +
  'brief that works, then improve what the player sees and feels most. Stop when the acceptance criteria are met and the pictures ' +
  'look good. No tests for helper scripts, no repeated benchmarks, no tables of measurements, no long documents. Pictures and other large files ' +
  'go to artifacts/B/<your part>/ (ignored by git), never to /tmp, which lies in the memory of this laptop.',
  'STAND-INS. The other parts are being built at this moment. Do not wait for them, do not read or repair their unfinished code, ' +
  'and do not start the whole game. `ts_contracts::Course` is a practice course in the measures of the real forest, and ' +
  '`ts_contracts::Stage` plays your plugin without a window, faster than real time, and saves pictures: write ' +
  'crates/<yours>/examples/<name>.rs like crates/contracts/examples/stage.rs, run it with `cargo run -p ts_x --example <name>`, open ' +
  'the PNG with the Read tool, judge it like a demanding player and improve it. That needs no screen and no lock. As soon as `cargo run -p thespade --example view` ' +
  'works, it shows the whole game as far as it exists.',
  'LOADING. Report to ts_contracts::Loading what your part has to load or prepare, and show one specimen of everything you draw while ' +
  'loading, as its documentation says: later the game must never stop for a moment because something is drawn for the first time.',
  'CODE. Rules of the game go into the pure crates with unit tests, written first; engine crates are thin. Tunable values live in ' +
  'assets/data/<topic>.ron, embedded with include_str! and checked by a test. Everything must also compile for the browser: ' +
  '`cargo clippy --target wasm32-unknown-unknown --profile web -p ts_x -- -D warnings`. The engine changed a lot recently: read the ' +
  'pinned sources and examples before you write engine code. Useful code of the experiments in spikes/ may be copied.',
  'Player-facing text only through keys; the ui part owns assets/i18n. If you need a new text, list key and Italian text in ' +
  'contractRequests. If you need a change in a shared path (crates/core, crates/collision, crates/contracts, crates/unify, ' +
  'bins/thespade, the root manifests), describe it there too and keep a local stand-in.',
  'MANIFESTS of your crates are yours: you may add every third-party crate that crates/unify lists, and our own crates as far as ' +
  'xtask/src/deps.rs allows (pure crates never depend on engine crates, engine crates only on ts_contracts and pure crates). Nothing else.',
  'Never run git commands that change state, cargo clean, cargo update, or anything that deletes target/. Report only what you ran, ' +
  'with the real result. If something does not work, say so.',
].join('\n')

const REPORT = { type: 'object', required: ['status', 'summary', 'commands'], properties: {
  status: { type: 'string', enum: ['done', 'partial', 'blocked'] },
  summary: { type: 'string', description: 'What works, what does not, and what the integrator has to know. At most 300 words.' },
  pictures: { type: 'array', items: { type: 'string' } },
  commands: { type: 'array', items: { type: 'object', required: ['cmd', 'passed'], properties: {
    cmd: { type: 'string' }, passed: { type: 'boolean' }, note: { type: 'string' } } } },
  contractRequests: { type: 'array', items: { type: 'string' } },
  openIssues: { type: 'array', items: { type: 'string' } } } }

const FINDINGS = { type: 'object', required: ['verdict', 'findings'], properties: {
  verdict: { type: 'string', enum: ['pass', 'fail'] },
  findings: { type: 'array', items: { type: 'object', required: ['id', 'severity', 'title', 'evidence', 'expected'], properties: {
    id: { type: 'string' }, severity: { type: 'string', enum: ['blocker', 'major', 'minor', 'nit'] },
    title: { type: 'string' }, evidence: { type: 'string' }, expected: { type: 'string' } } } } } }

const PARTS = [
  {
    id: 'ground', title: 'The controller that moves every body',
    owns: ['crates/collision', 'spikes/s9-collision'],
    brief: `crates/collision was drafted from an earlier state of spikes/s9-collision. Since then the experiment has repaired two defects at their root: a hero who is caught for
good between a bank and a leaning trunk or in a fork (tests/stuck.rs), and a hero who slowly sinks into what he touches while a key stays pressed (the push-out in
mover.rs; it was finished and green, only its speed was still being looked at). Bring this controller (contacts.rs, sweep.rs, mover.rs; read REPORT.md) behind the interface of crates/collision.
- The public interface stays exactly as it is: ten other parts are being built on it at this moment. You may only add. What crates/collision has beyond the experiment stays: Floor (platforms that carry from above), Nearby,
graze, probe and cast, and that nothing stops a hero on gentle hills.
- Never leave crates/collision in a state that does not compile or fails its tests, not even for a minute. Work in a copy (for example in artifacts/B/ground, as a crate of its own with its own target folder: the crate is pure
and compiles in seconds) and bring the finished version over in one go. Then run the checks of ts_collision and ts_contracts at once.
- Bring the tests of the experiment along as far as they apply. Runs longer than 20 seconds stay behind #[ignore].
- You have one and a half hours. If the new controller is not better in every respect by then, keep the present one, port what you can prove, and say so.`,
    acceptance: [
      'All present tests of ts_collision and ts_contracts pass unchanged, and the program of the endurance run (ignored test) passes once.',
      'The four places, the 144 passages and the 100 forks of tests/stuck.rs let the hero out; no run stops on open ground; a hero who presses into a corner for three minutes, also 140 m from the origin, stays within 1 cm.',
      'One hero, ten enemies and the camera take at most 0.1 ms per step in a native release build (one measurement).',
      'cargo test, clippy with warnings denied (native and wasm32) and fmt for ts_collision; clippy --all-targets for ts_contracts.',
    ],
  },
  {
    id: 'forest', title: 'The forest: land, trees, platforms, vines and places',
    owns: ['crates/worldgen', 'crates/flora', 'crates/routes', 'crates/world', 'assets/data/world.ron'],
    brief: `Plan 5.8, 5.9 and 6.4. Turn the forest of spikes/s2-forest (REPORT.md, scene.rs, geometry.rs, rng.rs, forest.rs) into a place to roam.
That generator is proven: in Chrome on this laptop it holds 60 frames per second with 400 draw calls and 570,000 triangles. It builds cells of
13.6 m from a seed, each with five merged meshes in three levels of detail, but only along a camera path. Keep its vertex format: the light part brings the shaders of the experiment along.
- The draw calls have to come down to 250 with the shadow pass, because the rest of the game needs the time: merge both layers of foliage of a cell, and its wood with the vines that only decorate; larger cells far away.
- Area: about 280 m x 280 m around the origin, closed by a ridge and dense trees that nobody can pass. In the middle la Grande Ceiba, a
colossal tree (trunk radius 4 to 5 m, buttress roots, 70 m high) with Places::heart at its foot. The start (Villaggio Sospeso) lies about 90 m
from it. Three places with one ancient seed each, about 100 m from the start and from each other, each with its own look: La Fangaia (mud pools,
rotting logs, home of trolls), Il Cantiere d'Acciaio (stumps, log piles, abandoned machine parts, home of robots), La Tana Profonda (dark and
dense, webs, home of spiders). Landmark names: luogo-villaggio, luogo-fangaia, luogo-cantiere, luogo-tana, luogo-ceiba. An altar at the start,
at each seed and at the Ceiba.
- Ways through the trees: platforms (ts_collision::Floor, radius 2.5 to 3.5 m, 8 to 14 m above the ground) around giant trunks, 15 to 24 m apart.
Between two neighbouring platforms hangs a vine that can be grabbed, anchored 11 to 15 m above them with its tip about 1 m above their level,
as in ts_contracts::Course. Ladder vines lead up at the start, at every seed and at every third platform. By vine one can get from the start
to every seed and to the Ceiba, and everything can be reached on foot as well. The seeds lie on a platform or on the ground beside one.
- Solids: every trunk, branches thicker than 25 cm as two or three capsules, large roots, logs, machine parts. Nothing solid within 1.2 m of the way of a swing.
- Meshes: the whole area in full detail would need more than 1 GB. Keep the farthest level of everything and build the two nearer levels around the
camera ahead of time, a small piece per frame (at most 2 ms in the browser), nearest first, with hysteresis. The view distance is 120 m. Multiply all distances by ts_contracts::Detail::reach, which may
change at any time: weak machines ask for less, strong ones for more. Never show a hole.
- Size, places, their looks and the seed come from assets/data/world.ron. Nothing in the code knows how large the area is or how many places it has: for the full game the same code lays out 1 km x 1 km. Give the meshes RenderAssetUsages::default(): without the copy in the main world WebGL2 became twice as slow (see
"keep" in spikes/s2-forest/src/config.rs).
- Each mesh gets a ts_contracts::Surface (Mud and Metal for the mud pools and the machines); the light part adds the material later. In your example use plain StandardMaterials per Surface.
- Draw the vines of ts_contracts::Vines so that they follow Vine::shown with a soft bend. They must stand out from the decoration: thicker, with fresh leaves and a flower at the grip.
- Report to Loading as "forest": insert Realm and Vines, and report 1 when the surroundings of the start are complete. Budget in the browser: 6 s. The forest is always the same: its seed is in assets/data/world.ron.`,
    acceptance: [
      'Tests: the same seed gives the same forest; every seed place and the Ceiba can be reached from the start over the graph of platforms and vines and, with the Mover of ts_collision, on foot; no solid is closer than 1.2 m to the way of a swing; start, altars and seeds are free.',
      'Counted from 40 random viewpoints on the ground and on platforms with a reach of 1: at most 250 draw calls including shadows and 600,000 triangles.',
      'A test lays out an area of 1 km x 1 km with ten places from other data (land, trees, platforms, vines, solids; no meshes) and proves its routes.',
      'A test moves the camera at 15 m/s through the area: every cell in view always has a mesh, and the memory of all meshes stays below 500 MB.',
      'Pictures of the start, a platform with its vine, each of the three places, the Ceiba, and a view from high up, checked by you.',
      'cargo test, clippy with warnings denied (native and wasm32) and fmt for your crates.',
    ],
  },
  {
    id: 'hero', title: 'The hero moves: input, running, leaping, swinging, camera',
    owns: ['crates/input', 'crates/traversal', 'crates/nav', 'crates/player', 'crates/camera', 'assets/data/hero.ron', 'assets/data/camera.ron'],
    brief: `Plan 5.7 and 5.8. This part decides whether the game feels good: fluid and extremely responsive with a trackpad alone.
- ts_input: port spikes/s3-input/src/input (own listeners in the browser, engine messages natively) and fill FrameInput and Intent. Every press reaches exactly one fixed step. Keys: Enter main action, Tab and Shift powers, Space
or a short right click dodge, 1 and 2 weapons, W A S D and arrows as an alternative to the pointer, Q and E for the two powers as well (on Windows five presses of Shift open a dialog), Esc or P pause, F full screen. Mind the Mac: a click
with Ctrl held is a right click there, and a pinch arrives as a wheel with Ctrl. Only while AppState::InGame and Phase::Running; menus read the engine's own key state, which has to work in every
state. The Enter that starts or continues the game in a menu never acts in the game.
- Running: click or hold on the ground and the hero runs there or towards the pointer, around trunks, never jittering at the goal; 6 m/s, quick to start, stop and turn. A click on an enemy (ts_contracts::pick) does not
move the hero. The pointer finds the ground with Solids::cast.
- Vines: MainAction::Grab is offered for a vine that can be reached (on foot within about 7 m and roughly ahead, in the air within the catch radius of the difficulty). Enter: the hero leaps in an exact arc to the vine, catches it
and swings with the momentum. The pointer or the keys steer and pump. Enter lets go with the speed of the swing; in the air the next vine can be caught. Help the player: on Facile a release towards a platform or a vine lands
there if it is at all possible. Ladder vines are climbed and lead onto the platform. Clicking a vine runs up, leaps and grabs by itself. The rules are pure code in ts_traversal, stepped at 60 Hz.
- The catch radius is ts_rules::trial(difficulty).catch_radius. Each step you move Vines: a released vine swings on and comes to rest.
- Dodge: a roll of 4 m, untouchable for 0.35 s. Dash messages move the hero through enemies. Wound pushes are applied. Conditions::pace slows the hero. While it strikes or casts it turns to the Target and slows down.
- MainAction in this order: LetGo, Grab, TakeSeed (within 2.5 m of a seed that Game does not have yet), Rekindle (within 5 m of the heart with all three seeds), Attack.
- The hero entity: created on entering InGame from Game, Realm::places and the full life and energy of ts_rules, removed on leaving. Respawn, Keep and SaveNow as the contracts say. A fall of more than 6 m
writes a Strike with Harm::Fall; ts_combat applies the difficulty, so that falls never hurt on Facile.
- ts_camera creates MainCamera at the start. In the game: behind and above the hero, 5.5 m away, zoom 2.5 to 11 m, orbit by FrameInput, otherwise it follows by itself gently; never inside trunks or below the ground (Solids::probe, radius 0.25);
smooth on steps and at the release of a vine; a little wider and calmer while swinging; Shake. In the title and the menus: a slow flight around the start. On CharacterSelect it stands still beside the start, 1.4 m above the ground and
level, with 6 m of free ground ahead of it: there the ui part shows the hero 3.5 m in front of the camera.`,
    acceptance: [
      'Tests in ts_traversal: a swing keeps its energy within 1 % over 10 s without pumping, a release goes along the arc, a leap reaches its goal within 10 cm, catching picks the vine ahead.',
      'A test plays the Course with scripted Intents only: from the start up the ladder and over all five platforms by vine within 60 s, once on Facile and once on Medio.',
      'A test runs 50 random clicks on the Course: the hero never stops short of a reachable goal and never jitters there.',
      'A press during any frame pattern (0, 1 or 3 fixed steps per frame) acts exactly once.',
      'Pictures from the camera: standing, running, in the middle of a swing, behind a trunk, title flight, checked by you.',
      'cargo test, clippy with warnings denied (native and wasm32) and fmt for your crates.',
    ],
  },
  {
    id: 'looks', title: 'The four heroes: bodies, clothes, weapons and animation',
    owns: ['crates/animation', 'spikes/s7-character', 'assets/characters', 'assets/vendor/characters', 'assets/LICENSES.md', 'assets/data/looks.ron'],
    brief: `Plan 5.1, 5.3 and 7.2. Material on this disk, all CC0: artifacts/M0/a0-assets/archives holds the Quaternius packs with a female and a male body (light and dark skin), 8 hair and brow pieces and 43 animations.
spikes/s7-character/tools/fetch.mjs already makes assets/vendor/characters/body.glb and clips.glb from them (licences in assets/LICENSES.md). No network is needed.
- Make four heroes that one recognises at once, as files assets/characters/<ambra|toro|iara|zeno>.glb (in git, together at most 12 MB, each at most 20,000 triangles) plus clips for the female and the male body: Ambra, agile hunter; Toro, massive guardian;
Iara, shaman of the waters; Zeno, inventor. The bodies wear only shorts. Make clothes from the body itself: copies of its faces, moved out along the normals by 4 to 15 mm, following the same joints, with cloth, leather and metal of their own
(tunic, trousers, boots, bracers, belt), and rigid pieces on joints (hood, shoulder plates, quiver, goggles, feathers, amulets). Earthy, worn, believable: no superhero suits, no bare skin suits.
- The eight weapons of plan 5.3 as models built in code or by the tool, held properly in the hand; the other weapon is worn on the back or belt.
- ts_animation gives every entity with a Figure its model as a child (the files look along +Z, the game along -Z) and shows what the body does: standing, walking and running by speed without sliding feet, leaping, falling, landing, rolling, swinging on a vine with
both hands on the rope (two-bone reach for the arms, legs trailing, body in line with the rope), climbing, blows for each kind of weapon, shooting, casting, being hit, falling defeated. Everything blends within 0.1 to 0.2 s. Blows and casts
land at Act::LANDS of the deed: stretch the clips so that the picture agrees. For the hands on a vine use Vine::shown. On the screen where the hero is chosen the
Figure has no Body and stands at ease. Clips: Idle_Loop, Walk_Loop (1.0 m/s), Jog_Fwd_Loop (5.9 m/s), Sprint_Loop (9 m/s), Jump_Start, Jump_Loop, Jump_Land, Roll, Sword_Attack, Punch_Jab, Punch_Cross, Pistol_Shoot, Spell_Simple_*, Hit_Chest, Hit_Head, Death01 and more.
- Standard material, at most three materials per hero, textures of at most 1024 px. The WebGL2 build allows 16 textures per shader and has no storage buffers: check in the pinned sources that skinning works there.
- The files must come out of the tool again from the archives, bit for bit; record sources and licences.`,
    acceptance: [
      'Pictures: the four heroes side by side from the front and from behind; each weapon in the hand; run, leap, swing on a vine, roll, blow, shot, cast, defeat. Checked by you: nothing pokes through, no broken joints, feet on the ground.',
      'A test loads all four files and finds every clip and joint that the code names.',
      'node spikes/s7-character/tools/fetch.mjs --check passes and covers the new files.',
      'cargo test, clippy with warnings denied (native and wasm32) and fmt for your crate.',
    ],
  },
  {
    id: 'combat', title: 'Fights: eight weapons, eight powers, damage and effects',
    owns: ['crates/rules', 'crates/arsenal', 'crates/combat', 'crates/powers', 'assets/data/weapons.ron', 'assets/data/powers.ron', 'assets/data/rules.ron'],
    brief: `Plan 5.3, 5.4, 5.6 and 5.10 (levels and experience).
- ts_rules holds difficulty and levels already, and other parts use it: extend it with damage, critical hits and conditions, and keep what is there. ts_arsenal (pure, tested): all weapons and powers as data.
- ts_combat: MainAction::Attack with Intent::main. Every weapon feels different: bow and crossbow and staff shoot (holding Enter charges the bow), blades combine three quick blows, hammer and axe are slow and wide and throw enemies back, the
scythe sweeps, the electric glove jumps to a second enemy, the crossbow with the hook pulls light enemies closer. A press during a blow counts for the next one. The Target is the enemy that was clicked (ts_contracts::pick) or else the
nearest one ahead; shots fly to it. Keys 1 and 2 switch (Hero::held and Figure::held). Act tells the animation what to show; the blow lands at Act::LANDS, when the animation strikes, not at the press, but the first movement starts at once.
- Damage as the contracts say: Strike to Wound to Defeat, Conditions counted down, life back out of a fight by difficulty, Phase::Fallen when the hero has no life left, Game kept up to date. When
the level in Game rises, full life and energy rise with it (ts_rules) and are filled up.
- ts_powers: all eight powers of plan 5.4 with energy and recharge, first on Tab, second on Shift. A power that cannot be cast gives Sound::CannotCast and no effect. Each one is a small spectacle and easy to tell apart.
- Effects: draw every ts_contracts::Burst and the shots in flight: particles, rings, flashes, trails, cheap on WebGL2 (few draw calls, no compute, nothing allocated per frame). Strong blows slow Time<Virtual> down to 5 % for 40 to 80 ms (nobody else touches its speed) and
write Shake. Damage numbers are not needed; the ui part shows the life of the target.
- In your example use capsules as hero and as enemies on the Course.`,
    acceptance: [
      'Tests on data and rules: every weapon and every power of ts_core has an entry; difficulty multiplies as in plan 5.6.',
      'Tests with the engine but without a window: each weapon defeats a standing enemy in a plausible time (3 to 8 s against a normal enemy at level 1); each power does what plan 5.4 says; one press gives one blow; a stunned enemy takes no turn; the hero\'s defeat sets Phase::Fallen.',
      'Pictures of each power and of three weapons in action, checked by you.',
      'cargo test, clippy with warnings denied (native and wasm32) and fmt for your crates.',
    ],
  },
  {
    id: 'enemies', title: 'Monsters, robots and trolls that ambush the hero',
    owns: ['crates/ai', 'crates/enemies', 'assets/data/enemies.ron', 'assets/data/encounters.ron'],
    brief: `Plan 5.5 and 5.6.
- Three enemies, one per family: Ragno Tessitore (a spider as large as a calf, quick, jumps at the hero, its web slows him), Drone Segatore (flies at head height, circles, dives with its saw), Troll di Fango (2.8 m tall, slow, throws mud from afar and swings its fists).
- Their models are built in code, 3,000 to 8,000 triangles each, with standard materials: believable proportions, muscles, joints, moss, rust, eyes that glow a little. Realistic and threatening, not toys: shape them from many smooth parts with noise, not from bare spheres and boxes.
Animated by code: the spider's feet stay on the ground while it walks, the drone tilts in flight and its saw spins, the troll swings its weight. The warning before each attack (Deed::Windup) is easy to read. Being hit, stunned and defeated is visible; the defeated dissolve after 2 s (Effect::Vanish).
- ts_ai (pure, tested): perception, approach around trunks without getting stuck, distance and turns within a group (at most two attack at once), attack with warning, recovery, retreat; reaction to Conditions (stunned, slowed, distracted). Numbers for Medio from your data files, the rest from ts_rules::trial of the running game.
- Movement with ts_collision::Mover; Wound pushes. Enemies stay on the ground (the drone in the air). A hero high up in the trees is reached by the drone, and by the troll's mud.
- The director: while the hero roams, enemies attack at random as in plan 5.5, by ts_rules::trial (calm, group) and the time since the last fight; never within 25 m of an altar and never in the first 45 s. They come from out of sight, with Banner "avviso-imboscata" and Sound::Ambush. Each seed is guarded by two or three of the family that lives
there: trolls at Realm::places.seeds[0], robots at seeds[1], spiders at seeds[2]. At most six enemies at a time.
- What the enemies throw (mud, webs) you draw yourself. Remove everything on leaving InGame and on Respawn.
- The next kind of enemy must be one entry in the data, one model and one behaviour, without a change to the others: the full game has nine kinds and three bosses.`,
    acceptance: [
      'Statistical tests of the director for the three difficulties, seeded; tests of each behaviour.',
      'A test on the Course for each kind: it finds a hero who stands 25 m away behind trunks, warns, strikes and hurts him within 20 s; none is stuck for longer than 2 s in ten minutes of chasing a running hero.',
      'Pictures of each enemy standing, attacking and hurt, from 4 m and from 12 m, checked by you.',
      'cargo test, clippy with warnings denied (native and wasm32) and fmt for your crates.',
    ],
  },
  {
    id: 'ui', title: 'Menus, display, story and every Italian text',
    owns: ['crates/i18n', 'crates/ui', 'crates/hud', 'crates/story', 'assets/i18n', 'assets/data/story.ron', 'GUIDA.md'],
    brief: `Plan 5.2 to 5.4, 5.6, 5.7, 5.10, 5.11 and 5.13. It has to feel like a console game: calm, dark, golden accents, large type, short transitions, everything with the keyboard (arrows, Enter, Esc) and with the pointer.
- ts_i18n: Fluent, assets/i18n/it/*.ftl embedded, typed keys, a test that every key used in the code exists. Font assets/fonts/Cantarell.
- Screens (AppState): loading with a bar from Loading::share and a tip (it covers everything behind it); title "TheSpade Adventures" with "Premi INVIO per iniziare" over the live forest; main menu Continua (only with a SavedGame), Nuova partita, Opzioni, Superpoteri, Comandi, Riconoscimenti and, in the desktop program only, Esci; choice of the hero with four cards, a turning Figure 3.5 m in front of the
camera with its soles on Solids::ground, its two weapons and two powers explained, then the difficulty (Facile first and preset, Medio, Difficile); question before a saved game is overwritten.
- In the game (Phase): pause with Riprendi, Salva, Opzioni, Superpoteri, Comandi, Torna al menu, which saves with Keep before it leaves (the pause also comes by itself on FrameInput::is_interrupted); fallen with Continua dall'ultimo altare; won with a short epilogue.
- Options: difficulty, quality (Automatica, Bassa, Media, Alta), speed or sharpness (Settings::is_smooth), volume, camera shake, full screen; stored in Options. During a game the difficulty also changes in Game.
- Saving::Conflict: ask in plain words whether to replace the game that another device has saved meanwhile (Overwrite) or to go back to the menu.
- The pictures of the keys say what is written on the keys of Italian keyboards: Invio, Tab, Maiusc, Esc. Everything stays readable and in its place from 1280 x 720 to 3840 x 2160 and from 4:3 to 21:9.
- The list of superpowers (hero, key, name, effect, energy, recharge) is a requirement of the player, in the menu and in GUIDA.md.
- ts_hud: life and energy, both powers with key name and recharge, weapon in hand, what Enter does now with its key, target with name and life, seeds found, a compass with the next goal, Banner, names of places on first entry, saving indicator, a red edge when hurt. Nothing may cover the hero.
- ts_story: a glowing seed at every place that Game does not have; TakeSeed and Rekindle; experience and levels by Defeat and SeedFound (ts_rules::learn, worth, seed_worth); altars heal and send Keep when the hero comes within 3 m; three or four short lines of story as banners; the ending.
- Italian without mistakes, with proper accents, informal address (tu), as plan 5.13 asks.`,
    acceptance: [
      'Tests with the engine but without a window: title to game with the keyboard only and with the pointer only; continue; overwrite question; pause and back; change of an option; fallen and on; all three seeds and the ending.',
      'A test finds no player-facing text outside assets/i18n in your crates, and no key without a text.',
      'Pictures of every screen and of the display during the game at 1280 x 720, checked by you: nothing cut off, nothing overlapping.',
      'cargo test, clippy with warnings denied (native and wasm32) and fmt for your crates.',
    ],
  },
  {
    id: 'light', title: 'Light and materials: how the forest looks, and 60 frames per second',
    owns: ['crates/materials', 'crates/render', 'crates/quality', 'assets/data/graphics.ron'],
    brief: `Plan 6.4 and 7.2. Turn the materials of spikes/s2-forest (looks.rs, lean.wesl, lean_shadow.wesl, upscale.wesl, textures.rs, scaler.rs) into the look of the game.
- ts_materials adds a material to every entity with a ts_contracts::Surface, and to nothing else. Keep the lean shader: on WebGL2 in Chrome it takes 11 ms per frame
where the standard material takes 50 ms.
- The goal is a real rainforest on a humid morning. Sun patches against deep shade, warm sun and cool green shade, light through leaves, haze that thickens with distance and near the ground,
shafts of light as cheap cards, wet bark with moss, a floor of leaf litter, roots and mud, more variety in the leaves. The test picture artifacts/M0/status/forest-test-scene.png is too
flat and grey: more contrast, more depth, less uniform fog. GrabVine glows softly so that one sees it from 25 m.
- It has to fit every machine. ts_quality chooses by the measured frame times, starting from what the first seconds show: first the render scale, then ts_contracts::Detail::reach, shadow size and small extras, in both directions, in small steps that
nobody notices. This laptop must end at a reach of 1 and a scale between 67 and 100 %. When the main thread is the bottleneck, fewer pixels do not help: lower the reach. Bassa, Media and Alta are fixed levels from assets/data/graphics.ron, Automatica moves
between them and beyond. The full game adds a level for WebGPU there.
- On a screen with a very high density (Mac, 4K) the 3D image is never larger than 2560 x 1440 pixels.
- ts_render dresses the entity with MainCamera: tone mapping, exposure, fog, anti-aliasing that works on WebGL2 (FXAA; see spikes/s1-web/REPORT.md for what must never be
requested there: it stops the renderer), the sun with one shadow cascade, sky colour. The three rules of spikes/s2-forest/REPORT.md for the scaler "override" apply. Heroes and enemies use the engine's standard material: give them light that fits the forest.
- Render scale: the 3D image has between 1280 x 720 and full resolution, the interface always has full resolution (scaler "override" of the experiment). A governor in ts_quality (pure, tested) holds 60
frames per second, or 30 when Settings::is_smooth is false, by moving the scale smoothly. Sharpen a little when scaling up.
- Settings::quality and is_smooth of ts_contracts::Options take effect at once (is_smooth = false: aim at 33 ms instead of 16.7 and use the time for sharpness).
- No hitches: every combination of your materials has been drawn once before Loading is done.
- A little life in the air around the camera: pollen in the sun, falling leaves, very cheap.
- For your pictures: if \`cargo run -p thespade --example view\` works by then, it shows the real forest. Otherwise bring the generator of the experiment along as example code.`,
    acceptance: [
      'Tests of the governor with a weak, an average and a strong imaginary machine: it settles without swinging, reacts to overload within half a second and never leaves its limits.',
      'Pictures from the ground, from a platform and towards the sun, checked by you against the rubric of plan 7.2.',
      'One measurement in Chrome under `flock target/browser.lock` (copy the bench set-up of spikes/s2-forest, one run of 15 s): at least 58 frames per second on average at 1280 x 720 or more.',
      'cargo test, clippy with warnings denied (native and wasm32) and fmt for your crates.',
    ],
  },
  {
    id: 'server', title: 'Saving, server and web page',
    owns: ['crates/save', 'crates/net', 'bins/thespade-server', 'web', 'config'],
    brief: `Plan 5.12, 6.6 and 6.7.
- ts_save (pure): one saved game and the settings, versioned, with checksum, in SQLite or as JSON files behind one trait; written atomically with one backup copy; damaged data is reported and never crashes. Later versions of the game must load what this one
saves: keep a sample of version 1 as a test file, and show with a small imaginary version 2 how a migration is added.
- bins/thespade-server: axum, the interface of plan 6.7 (save, settings, config, health) and the files of dist/web with Brotli or gzip, correct content types and caching. Configuration config/thespade.toml, made from the example on the first start, THESPADE_* variables override. It listens on the network and prints the addresses that other
devices can open. Sizes are limited, paths cannot leave the folder, foreign origins cannot write. What it says to the player is Italian.
Its command line, which the platforms part relies on: thespade-server [--config FILE] [--web FOLDER] [--data FOLDER] [--port PORT] [--open]. Without --web it takes the folder web beside the program, or else dist/web. --open opens the game in the standard browser
on Windows, macOS and Linux; started without any argument, as by a double click, it does that by itself. If the port is taken, it says so and tries the next ones. Ctrl+C ends it cleanly on all systems.
- ts_net: at the start read SavedGame and Options; on SaveNow store Game and report Saving; store Options when they change; when the page is hidden or closed send the last state once more. In the browser with fetch, natively with ts_save directly in the data folder
that Windows, macOS and Linux each have for programs. If another device has saved meanwhile: Saving::Conflict and SavedGame as the contracts say, Overwrite replaces it. No server: the game still runs and says that saving failed.
- web: index.html and boot.js from spikes/s1-web/web for the WebGL2 bundle: progress of the download, clear Italian messages when WebGL2 or WebAssembly with SIMD is missing or only drawn by software, the canvas in physical pixels over the whole page, no scrolling,
a message with "Riprova" when the game does not get ready in time. window.__thespade with state() and command(json) stays as it is in spikes/s1-web: e2e/play.mjs and crates/app/src/hooks.rs rely on it. The bundle lies in web/gl/, its assets in web/assets/. Safari has its own words for some things (full screen, start of sound): look up what differs and be careful.
- The game itself may not start yet while others build it: use the page of spike-s1-web as the bundle in your tests.`,
    acceptance: [
      'Tests: save and load over HTTP with both storages, second device gets 409, oversized and damaged data, path traversal, foreign origin, two writers at once, server restart keeps the game, migration from an older version.',
      'With `node e2e/tools/run-page.mjs` under `flock target/browser.lock` the page starts in Chrome from your server, and a save written by ts_net is there after a reload.',
      '`cargo check -p thespade-server --target x86_64-pc-windows-gnu` passes with CARGO_TARGET_DIR=target/cross (only for this command: it is a folder of its own for other systems).',
      'cargo test, clippy with warnings denied (native, and wasm32 for ts_net) and fmt for your crates.',
    ],
  },
  {
    id: 'platforms', title: 'Runs everywhere: start, package and check on Windows, macOS and Linux',
    owns: ['xtask', 'e2e', '.github', 'README.md'],
    brief: `Plan 0.3, 0.4 and 7.1. The owner insists that the game runs on several platforms. Rust is all that somebody needs who builds it, plus the packages that the README names for each system.
- \`cargo xtask play\` builds what is missing (web bundle of the package thespade, with --opt when wasm-opt is there; server), puts web/, the bundle and assets/ together in dist/web, starts the server and opens the browser. \`cargo xtask serve\` does it without building,
\`cargo xtask desktop\` builds and starts the desktop program. The same commands on all three systems. The command line of the server: thespade-server [--config FILE] [--web FOLDER] [--data FOLDER] [--port PORT] [--open]; the server part builds it at this moment.
- \`cargo xtask dist [--target x86_64-pc-windows-gnu]\` makes a folder dist/TheSpade-<system>/ that can be copied to another computer and started by a double click: server with web/, desktop program with assets/, example of the configuration, LEGGIMI.txt (Italian), GUIDA.md, licences.
For Windows it is cross-built here (x86_64-w64-mingw32-gcc is installed): no console window behind the desktop program, and only libraries that every Windows has (check the imports with x86_64-w64-mingw32-objdump -p; libgcc or winpthread must not appear).
- \`cargo xtask platforms\` type-checks thespade and thespade-server for x86_64-pc-windows-gnu and aarch64-apple-darwin in the build folder target/cross, because another target in target/ blocks every other build. The orchestrator has already done this once:
one call with both --target options and CARGO_TARGET_DIR=target/cross. The C code of SQLite cannot be compiled for macOS here; LIBSQLITE3_SYS_USE_PKG_CONFIG=1 SQLITE3_LIB_DIR=/nonexistent SQLITE3_STATIC=1 leaves it out for the check. A missing rustup target is named, not installed.
- .github/workflows/ci.yml for ubuntu, windows and macos: the quick gates, the package, upload of the package. It cannot run here and nothing is pushed: check that it is valid YAML and that every command in it exists.
- e2e/play.mjs --browser chrome|brave|firefox|all: plays the game with real keys and pointer events, as plan section 9 B, exit criterion 2 says. It looks at the game through window.__thespade: state(), and command(json), for example
command({ project: [x, y, z] }) for the place of a point of the forest on the canvas; state().texts gives the place of every button. crates/app/src/hooks.rs (feature testhooks of thespade) documents them. The desktop program takes the same commands, and keys, pointer and pictures too, line by line
on its standard input when it is started with --remote: let the same script play it (--desktop). Assertions on the state, never on pixels; a picture and the state of every step go to artifacts/B/play/<browser>/, with one report.json. Build on e2e/tools/run-page.mjs (close the page before the browser). It must stand a
slow machine: wait for states, not for times. Until the whole game runs, try it on whatever runs.
- README.md: what it is, what to install on Windows, macOS and Linux, how to start, how to play on another device in the network (firewall), where the saved game is, how to build the packages, what has been played, built or only checked on which system.
- The existing commands ci and build-web keep working. The build of the release for Windows takes long: start it once, at the end, with low priority (nice) and -j 3.`,
    acceptance: [
      '`cargo xtask platforms` passes for the present tree.',
      '`cargo xtask play` and `dist` work from a state without dist/ (move nothing of others away; use another output folder while you test). The package for Linux starts from another folder.',
      'The package for Windows is built, and its programs import only system libraries.',
      'e2e/play.mjs passes every step that the present game can do in Chrome, Brave and Firefox, and says clearly which step fails and why.',
      'cargo test, clippy with warnings denied and fmt for xtask; node --test for the pure helpers of e2e.',
    ],
  },
  {
    id: 'sound', title: 'Sounds and music, made by the game itself',
    owns: ['crates/audio', 'assets/data/audio.ron'],
    brief: `Plan 5.11 and 6.3. No sound files: everything is synthesised by our own code from a seed, so there is nothing to license.
- One sound for every ts_contracts::Sound, at least three variants of the frequent ones (steps, blows, hits), with place and distance. A living forest: wind in the leaves, insects, birds, frogs, distant drops, all from the direction of the camera. Quiet music that follows the state: title, roaming, fight, victory.
- It must sound natural, not like an old arcade machine: filtered noise, resonances, envelopes, soft reverb. Listen with numbers: write the waves to files in artifacts/sound, look at level, spectrum and length, and compare with what the real sound would have.
- Make the waves while loading in small pieces (Loading, "sound"), together at most 1.5 s of work in the browser and 30 MB. In the browser sound may only start after the first key press or click; it must start by itself then, and stop while the page is hidden (Safari is stricter than Chrome here). Read how the engine's audio works on wasm32 in the pinned sources. If it stutters on the single thread of the browser, use
Web Audio directly with web-sys (the features are switched on already) behind the same interface.
- Volume from Options, soft limiting, at most 24 voices, the nearest and newest win. A computer without a sound device plays on in silence.
- The next sound is one entry in the data or one small recipe: the full game adds many.`,
    acceptance: [
      'Tests: every Sound has a wave without clipping, without a click at its ends, with a plausible length and level; voices are limited; the volume 0 is silent.',
      'One run in Chrome under `flock target/browser.lock` with a small page of your own: sound starts after the first key press and does not disturb the frame rate.',
      'cargo test, clippy with warnings denied (native and wasm32) and fmt for your crate.',
    ],
  },
]

const isBlocking = f => f.severity === 'blocker' || f.severity === 'major'
const card = p => 'YOUR PART: ' + p.title + ' (' + p.id + ')\nYou own only these paths: ' + p.owns.join(', ') + '\n' + p.brief +
  (cfg.extra[p.id] ? '\nAlso: ' + cfg.extra[p.id] : '') + '\nAcceptance criteria:\n- ' + p.acceptance.join('\n- ')
const ask = async (prompt, opts) => { // an agent that dies on a connection error gets a second try
  const answer = await agent(prompt, opts)
  if (answer) return answer
  log('No answer from ' + opts.label + ': trying once more')
  return agent(prompt + '\nSomebody may have begun this work before you: look at what is there and go on from it.', opts)
}

const waiting = []
let busy = 0
const fill = () => {
  while (busy < cfg.maxParallel && waiting.length) {
    const { work, done, failed } = waiting.shift()
    busy++
    work().then(done, failed).then(() => { busy--; fill() })
  }
}
const FIRST = { Build: 0, Review: 1, Repair: 2 } // what still has most of its way ahead goes first
const inTurn = (prompt, opts) => new Promise((done, failed) => {
  waiting.push({ rank: FIRST[opts.phase], work: () => ask(prompt, opts), done, failed })
  waiting.sort((a, b) => a.rank - b.rank)
  fill()
})

const build = async part => {
  const report = await inTurn(RULES + '\n\n' + card(part), { label: 'build:' + part.id, phase: 'Build', schema: REPORT, ...MAX })
  if (!report) return { id: part.id, report: null, review: null, repair: null }
  const review = await inTurn(
    'You are an independent reviewer: you did not write this code, and your job is to find what will spoil the game for the player or break the other parts.\n' + RULES + '\n\n' +
    card(part) + '\n\nThe owner reports: ' + JSON.stringify(report) +
    '\n\nRun the acceptance commands and the examples yourself, open the pictures, and read the code. Try what a player does and the owner may have forgotten. You may add a failing test inside the owned paths that proves a defect; repair nothing. ' +
    'Check the rules A BASE and PLATFORMS as well: a shortcut that the full game would have to tear out is major. Take about 30 minutes. Severity: blocker = broken or a criterion unmet, major = the player notices it or another part cannot work with it, minor = could be better, nit = cosmetic. Only real defects with evidence.',
    { label: 'review:' + part.id, phase: 'Review', schema: FINDINGS, ...MAX })
  const open = review ? review.findings.filter(isBlocking) : []
  if (!review) log(part.id + ': no review, so it is unverified')
  const repair = !open.length ? null : await inTurn(
    RULES + '\n\n' + card(part) + '\n\nYou take over this part. A reviewer found these defects. Repair each one at its root, keep or add the test that proves it, and run the acceptance commands again. Change nothing else.\n' + JSON.stringify(open),
    { label: 'repair:' + part.id, phase: 'Repair', schema: REPORT, ...MAX })
  log(part.id + ': ' + report.status + ', ' + open.length + ' blocking findings' + (open.length ? repair ? ', repaired: ' + repair.status : ', no repair' : ''))
  return { id: part.id, report, review, repair }
}

const parts = PARTS.filter(p => !cfg.only || cfg.only.includes(p.id))
const all = await Promise.all(parts.map(part => build(part).catch(e => {
  log(part.id + ' stopped: ' + (e && e.message))
  return { id: part.id, report: null, review: null, repair: null }
})))
return {
  parts: all.map(r => ({
    id: r.id,
    status: !r.report ? 'missing' : r.repair ? r.repair.status : r.report.status,
    isReviewed: !!r.review,
    summary: r.report && r.report.summary,
    repair: r.repair && r.repair.summary,
    blocking: r.review ? r.review.findings.filter(isBlocking) : [],
    minor: r.review ? r.review.findings.filter(f => !isBlocking(f)).map(f => f.severity + ': ' + f.title) : [],
    pictures: r.report && r.report.pictures,
    contractRequests: [r.report, r.repair].filter(Boolean).flatMap(x => x.contractRequests || []),
    openIssues: [r.report, r.repair].filter(Boolean).flatMap(x => x.openIssues || []),
  })),
  needsAttention: all.filter(r => !r.report || !r.review || (r.repair || r.report).status !== 'done').map(r => r.id),
}
