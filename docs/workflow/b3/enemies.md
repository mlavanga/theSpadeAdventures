# Enemies: fair, dangerous everywhere, and never through each other

Owns: `crates/ai`, `crates/enemies`, `crates/rules`, `assets/data/enemies.ron`, `assets/data/encounters.ron`, `assets/data/rules.ron`.

Findings in `artifacts/B/reviews/enemies.md`:

1. `ambush-below-platforms`: an ambush that is announced also attacks up in the trees. What a spider keeps as distance stays within the reach
   of its web, and when the hero stands high the director makes sure that at least one of the group can reach him.
2. `troll-dead-band`: at every height difference at least one attack of the troll fits at the distance that it keeps.
3. `pain-without-damage`: no flash of pain when nothing is lost.
4. `field-never-forgets`: `Field` can forget a piece or everything, and `ts_enemies` calls that when `Realm` changes.
5. `drone-through-troll`: distances between enemies are measured between their upright bodies with their heights.
6. `difficile-balance`: measure again with a scripted player who uses the powers of the hero, dodges 60 % of the announced blows and has the
   level that belongs to that part of the game; then set groups, damage and pauses in `rules.ron` until the bands of plan §5.6 are met:
   Facile (the preset difficulty) must be friendly for somebody who plays such a game for the first time, Medio a real fight, Difficile
   40 to 70 % won. Every one of the four heroes has to be able to win with each weapon.

Then look at the enemies as a player: are the warnings before a blow clear in the shade of the forest and from 12 m, do they move with
weight, does a defeat look good (falling, breaking, dissolving), do groups surround the hero instead of standing in a row? The spider, the
drone and the troll already look good; improve only what you find weak, mainly movement: no sliding feet, no sudden turns, no floating.

Accepted when: a test for each of 1 to 5 fails without the change and passes with it; the numbers of 6 are in the report for each difficulty
and hero; `cargo test -p ts_ai`, `cargo test -p ts_rules`, then `cargo test -p ts_enemies` pass; clippy natively and for wasm32 without
warnings; pictures of anything you changed in `artifacts/B3/enemies/`.

**Note of the integrator, 24 December 07:12, for the repair.** `assets/data/weapons.ron` and `assets/data/powers.ron` in the main tree already
carry new numbers that answer the finding `difficile-by-weapon`: twin blades, scythe, axe and hammer gain, glove and crossbow lose a little
(before the repair of `shock-cancels-strike`: Difficile 56 % on average, every weapon between 37 and 77 %). Measure with them. When the shock is
repaired, tune `rules.ron` and `enemies.ron` until the bands hold: Facile ≥ 95 % also for a beginner, Medio 80 to 92 %, Difficile 40 to 70 % on
average and every weapon between 25 and 85 %. A combination that brought Medio to 93 %: enemy life 1.15, cooldown 0.85, apart 0.5, with
`enemy_damage` left at 1.0. If a single weapon falls out of the band because of the shock, change it in `weapons.ron` yourself and say so: you have that file
for this repair. The integrator writes the ADR with your final table.
