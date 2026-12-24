# Forest: trees, plants, vines and places as nature makes them

Owns: `crates/worldgen`, `crates/flora`, `crates/routes`, `crates/world`, `assets/data/world.ron`.
Works beside the item "surfaces", which owns materials, light and textures.

Leaves and plants now come from photographs: `ts_flora::Leaf` lists sixteen pictures (`assets/textures/plants.jpg`, upper half; look at it).
The leaves of trees are shoots that grow from the lower edge of their card and point outwards. The integrator only made all this appear
(pictures: `artifacts/B/photos/view/`). Give it the right shapes:

1. **Plants of the ground.** Each kind gets the size, number of cards and way of growing that it has in nature: ferns arch outwards, rosettes
   and calathea are low and wide, clover is a carpet, reeds stand at the mud, nettles and tall stalks stand in groups, seedlings alone.
   Several sizes and ages in a group, groups that belong together (damp, sunny, at the foot of trunks, on fallen logs), and a different
   mixture at every place: that belongs into the looks of `world.ron`, not into the code. The ground between them stays visible: leaves,
   roots, stones.
2. **Trees.** Every tree has leaves of one kind. Crowns and branches should be full and irregular, with sky between them; no clumps on
   a stick, no branch that ends in a ball. Small trees and tree ferns look like plants, not like umbrellas. Lianas, aerial roots and plants on the branches.
3. **Vines and ladders that can be grabbed** glow in one flat, fluorescent green. Ladders: two vines twisted from fibres with wooden rungs
   tied into them, with a few leaves. Vines: a thick natural vine with fresh leaves, and the flowers where the hands belong. They have to be
   found at once from 25 m, by brightness, form and flowers, without looking like plastic. (`crates/flora/src/vine.rs`, colours; the glow of
   `grab_vine` in `graphics.ron` belongs to "surfaces": agree by a line in contractRequests and assume a third of today's glow.)
4. **Platforms:** `F6-plank-gaps-sparkle` in `artifacts/B/reviews/forest.md`: a closed underside, dark joints instead of gaps that flicker;
   planks of different length at the rim, ropes, a railing here and there.
5. Findings in `artifacts/B/reviews/forest.md`: `F3` (the spot of the finale is free for every seed), `F4` (`Surroundings` of `ts_contracts`
   exists since: check that it is written), `F5` (2 ms per frame for building meshes: this laptop shows frames of 55 to 75 ms while cells are
   built, which is the most visible fault in the speed of the game), `F7` (the slab of an altar carries the feet), `F8` (sizes in the data).
   `hero-5` in `hero.md`: no pockets between trunk and root in which somebody who walks straight on is caught.
6. Keep the limits: 250 draw calls and 600 000 triangles at reach 1, counted by the test of `ts_world`.

Accepted when: pictures before and after of all places, from the ground, from a platform and from a vine, in `artifacts/B3/forest/`;
`cargo test -p ts_worldgen`, `-p ts_routes`, `-p ts_flora` one after the other, then `cargo test -p ts_world` and
`cargo test -p thespade --test routes` pass; clippy natively and for wasm32 without warnings; time per frame for building meshes in the
browser before and after in the report.

**Seen by the integrator (24 December, 07:38)** in `artifacts/B3/forest/new/`, for the review and the repair: in `91-high.png` a thick branch begins in the
air beside the trunk on the left, with its blunt end in full view. No branch may show its cut end; it has to grow out of the bark. Look for others
like it (crowns seen from the platforms and in flight, where the player spends most of the time).
