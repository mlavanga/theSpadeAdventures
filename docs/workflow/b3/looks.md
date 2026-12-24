# The four heroes: people one likes to look at for an hour

Owns: `crates/animation`, `assets/characters`, `assets/data/looks.ron`, `spikes/s7-character`, the entries of the heroes in `assets/LICENSES.md`.

1. **Look at them as the player does**: from behind at 4 to 6 m in the real forest, running, leaping, hanging on a vine, striking, and on the
   page where the hero is chosen, from the front at 2 to 3 m. (`cargo run -p thespade --example view -- <folder> <hero>`, the example `heroes`.)
   Improve what looks artificial first: stiff cloth and hair, skin like plastic, hands that hold nothing, feet that slide, poses that jump.
   Original characters, no resemblance to known ones, everybody fully dressed.
2. Movement: the roll begins like a high dive, it should be a quick low roll; running has weight in hips and shoulders; the hero leans into
   turns and looks where he goes; a small life of his own when he stands still. On a vine: the body follows the swing, legs forward on the way
   up and back on the way down.
3. Findings in `artifacts/B/reviews/looks.md`: `heroes-4` (the left hand holds the hammer, also at the top of the swing), `heroes-5` (blade
   and light of the second blow of the sickle: the animation goes from the side that `weapons.ron` names, and is not the same as the first
   blow), `heroes-6` (no jump when the weapon changes), `heroes-7` (a gesture with one hand for powers on a vine, and a flinch), `heroes-8`
   (braids). Also: `impulso_emp` with the crossbow in hand thrusts the crossbow forward; it should come from the free hand or the gauntlet.
4. **Weapons in the hand go through the body** (`artifacts/B/animation-repair/held.txt`, found by the last repair): Iara's staff goes through
   her head and feathers while she runs, Toro's axe through his right upper arm all the time that he stands, Ambra's blades and Zeno's crossbow
   through skirt and coat. Turn the grip, move the arm or choose another movement; `dress/worn.rs` shows how to test it. What a player cannot see
   from behind may stay.
5. Memory: about 150 MB of graphics memory for the four heroes. Relief textures of 512 pixels would give 100 MB; do it if nobody sees it.
   The files stay below 5 MB each.

Accepted when: `cargo test -p ts_animation` passes with a test for each repaired defect that a test can see; clippy natively and for wasm32
without warnings; film strips and pictures before and after for all four heroes in `artifacts/B3/looks/`; loading does not get longer.
