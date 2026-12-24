# Light and surfaces: a forest that one believes

Owns: `crates/materials`, `crates/render`, `crates/quality`, `assets/textures`, `tools/surfaces`, `assets/data/graphics.ron`.
Works beside the item "forest", which owns the shapes of trees, plants, vines and things.

Since the last review the surfaces come from photographs (`crates/materials/src/photos.rs`, `pictures.rs`, `tools/surfaces`): bark, fallen
leaves, stone, mud, planks, metal, and sixteen pictures of twigs and plants. The relief comes from a texture of slopes. This was joined by the
integrator and is not tuned yet. Make it look like a photograph of a tropical forest in the morning, at the same speed:

1. **Look first.** Pictures of the whole game before you change anything; compare every later step with them. The rubric of plan §7.2 asks
   for at least 3 of 5 everywhere; aim for 4. What the integrator saw: moss lies on ground and bark like a flat, too green layer; leaves of
   trees melt into round blobs at 10 to 25 m (try a sharper level of the texture, more contrast between leaves in the light and those behind
   them, a finer edge); the shade is very dark while the lit ground glares; the haze has one single tone; far trunks look all alike.
2. **The hero is hard to see in the shade.** Heroes and enemies must stand out from the ground at every place, without looking cut out:
   light from the sky from behind and above (a soft edge of light), a little more light on them than on the ground (`under_leaves`,
   `around` in `graphics.ron`), warm light where the sun comes through.
3. **Moss** should show the photograph below it and grow in the cracks and on the upper sides; a photograph of moss may help (Poly Haven,
   CC0; `tools/surfaces/sources.json`, entry in `assets/LICENSES.md`).
4. Findings in `artifacts/B/reviews/light.md`: `light-4` (shafts of light are cut off hard, absolute heights), `light-5` (stems thinner than
   a pixel break up into dashes: widen them in the vertex shader and make them fainter), `light-6` (one shader program is linked while the
   game runs), `light-7`, `light-8`, `light-9`. Some may be done already: check first.
5. Wetness, depth and air: a little gloss on wet leaves and mud, darker contact where trunks and stones meet the ground, warm light towards
   the sun and cool shade, pollen and dust in the shafts. No effect that the player notices as an effect.
6. Speed and loading stay as they are: Chrome on this laptop at least as fast as before you started, measured one after the other on a quiet
   moment with `artifacts/B/light/bench.mjs`; the pictures are ready within the time that they take now or less.

Accepted when: pictures before and after of at least twelve places and times (start, three seeds, four altars, heart, on a platform, on a
vine, looking up, looking towards the sun) in `artifacts/B3/surfaces/`; hero clearly visible in each; `cargo test -p ts_quality`, then
`cargo test -p ts_materials -p ts_render` pass; clippy natively and for wasm32 without warnings; the speed before and after in the report.
