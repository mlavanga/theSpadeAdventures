# Movement and camera: fluid in the first minute and after an hour

Owns: `crates/input`, `crates/traversal`, `crates/nav`, `crates/player`, `crates/camera`, `assets/data/hero.ron`, `assets/data/camera.ron`.

Play the running game with a script and look at films (a row of pictures) and at curves of position, speed and angle. What the player feels:

1. **Nothing jerks.** The body can jump by up to 0.35 m in one step when the hero walks onto roots, stones, ladders and platforms: model and
   camera follow smoothly (`Body` between two steps, `ts_camera`), without ever sinking into the ground. The camera glides past trunks
   instead of jumping, never shows the inside of a trunk or of the ground, and gives way to what is in front of it.
2. **Swinging is the heart of the game.** From the moment of the grab to the landing: the rope takes the weight, the arc speeds up and slows
   down, releasing at the right moment carries far and high, a vine in reach is caught without precision, the camera widens at speed and shows
   where one goes. Four vines in a row must feel like flying. Compare with the numbers of plan §5.2 and improve what is stiff.
3. **Every press answers.** `combat-2` in `artifacts/B/reviews/combat.md`: a dodge that is pressed during the step towards an enemy is
   remembered and begins as soon as it can. Enter that is still held when a game begins or resumes must not strike. A click right after
   leaving the full screen was missed once in Chrome.
4. Findings in `artifacts/B/reviews/hero.md`: `hero-5` (pockets between trunk and root: steer gently to the free side; the item "forest" also
   removes them), `hero-6` (vines may be replaced while somebody hangs on one), `hero-7` (the ladder that was just climbed is not offered
   again at once), `hero-8` (values that shape the feel into the data, rules into the pure crate). Some may be done already: check first.
5. **Saving and getting up.** `keep` in `crates/player/src/hero.rs` stores the last firm place, also when "Salva" or "Torna al menu" writes
   `Keep`, so after a defeat the hero may get up among guards although the button says "Continua dall'ultimo altare". Keep two places: where he
   goes on after loading, and the altar where he gets up after a defeat (contractRequest for `Progress` if it needs a field; keep a stand-in).
   `UI-7`: the time of play in `Game` grows every second, not only when something is saved, without writing `Keep`.
6. Running: turning on the spot, starting and stopping have weight, but answer within 100 ms. The speed of the feet matches the ground.

Accepted when: `cargo test -p ts_traversal`, `cargo test -p ts_nav`, then `cargo test -p ts_input -p ts_player -p ts_camera` and
`cargo test -p thespade --test routes` pass, with a test for each repaired defect; clippy natively and for wasm32 without warnings; curves or
film strips before and after of walking over roots, a ladder, a swing over four vines and the camera at a trunk in `artifacts/B3/movement/`.
