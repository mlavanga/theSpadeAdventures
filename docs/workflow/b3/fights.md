# Fights: readable, strong, and never in the way of the player's eyes

Owns: `crates/arsenal`, `crates/combat`, `crates/powers`, `assets/data/weapons.ron`, `assets/data/powers.ron`.

1. **The player always sees the hero and the enemies.** `combat-6`: the dust of the Scossa hides stunned enemies and the hero; it has to be
   thinner, lower and gone sooner. The light of a new level (`08-fight.png`, `12-ending.png` in `artifacts/B/play/joined/chrome/`) swallows
   the hero, and the circles of the ending float at the height of his waist: they belong on the ground, and hero and tree stay visible in the
   light. The ending is the reward for the whole game: a warm light that rises from the roots into the crown, calm and large, not a white
   glare.
2. **The jaguar of the Balzo** looks like a friendly cartoon (`combat-6`). It should be a fierce, less regular spirit of light: a lean head
   with narrow eyes and fangs, or only claws and a rush of light if that looks better.
3. **Blows feel strong.** Look at every one of the 8 weapons and 8 powers in the example `fights` and in the real forest: does the blow have
   a clear moment of impact (spark, short stop of the picture or of the enemy, push, sound message), does the light follow the blade, can
   one tell a hit from a miss, can one see where a shot goes? Improve what is weak. `heroes-5`: in the second blow of the sickle, blade and
   light go in opposite directions (`weapons.ron`, `from_left`; the animation itself belongs to the item "looks").
4. `combat-3` (the hook brings light enemies in front of the hero), `combat-4` (no full life for a fallen hero), `combat-5` (a shot remembers
   its blow; a charge works for every form or a test forbids it; the Balzo gets an `Effect` of its own: ask in contractRequests and keep a
   stand-in), `combat-7` (every press of a power leads to the power or to `Sound::CannotCast`).
5. `combat-2` (a dodge during the step towards an enemy) is solved by the item "movement", which remembers the press. Tell in your report if
   the step itself should be shorter.

Accepted when: tests of the four points of (4) exist and pass; `cargo test -p ts_arsenal`, then `cargo test -p ts_combat -p ts_powers` pass;
clippy natively and for wasm32 without warnings; pictures of all weapons, powers, level-up and ending in `artifacts/B3/fights/` in which hero
and enemies can be seen at every moment; no new draw call or pipeline after loading.
