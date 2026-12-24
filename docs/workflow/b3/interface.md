# Interface and story: the first minutes explain themselves

Owns: `crates/ui`, `crates/hud`, `crates/story`, `crates/i18n`, `assets/i18n`, `assets/data/story.ron`, `GUIDA.md`.

1. **The first two minutes.** Somebody who has never seen the game starts it with a trackpad or a mouse and a keyboard. At every moment it
   must be clear what to do next. Play the start in the running game (`e2e/play.mjs`, test hooks) and look at the pictures: is it said, once
   and at the moment it is needed, that a click on the ground moves the hero, how a vine is grabbed and released (Invio), how to climb, how to
   strike, dodge and use the two powers, that altars save and heal, where the first seed is? Short hints on the display, in Italian, one at a
   time, gone as soon as the player has done it, never again after that. Keep them out of the way of the eyes and of the prompt. The keys of
   the help page and of `GUIDA.md` must agree with the game.
2. `UI-11`: dark lines in the plate of the banners in Chrome. An even plate at every size of the window.
   The red edge when the hero is hurt floods most of the picture (`artifacts/B3/fights/chrome/count/toro-potere-1-0.png`): only the rim, never
   more than a third of its strength over the hero, and gone within half a second. A player who is hurt has to see even better than before.
3. The lit item of the main menu shifts by one when *Continua* appears after the player has moved: it stays on the same words.
4. A saved game that is damaged or from a newer version: the player learns in plain words what happened and what he can do, instead of finding
   only an empty menu (`Saving`, `SavedGame` in `ts_contracts`; if information is missing there, ask in contractRequests).
5. The name of a place that was discovered before is not announced as new after *Continua*. `ts_core::Progress::places_found` holds them:
   check that it works in the running game, also with a saved game from before.
6. After the ending and "Resta nella foresta" (`Progress::is_won`): the compass no longer points at the Ceiba, the heart cannot be rekindled
   again, the forest thanks the player in one line. The great light at the Ceiba is an effect of `ts_combat` (`effects/awakening.rs`);
   `ts_story` only keeps its beam. Look at both together.
7. The credits name what is new: the surfaces of the forest are photographs of Poly Haven (CC0 1.0, `assets/LICENSES.md`). The line about the
   game no longer says that everything comes from its code.
8. Read every Italian text once more as an Italian reader would: natural, short, no word-by-word translations, the same word for the same
   thing everywhere, the right apostrophes and accents.

9. The ancient seed throws no shadow: `NotShadowCaster` for its kernel in `crates/story/src/glow.rs`. Its shadow needs a shader program of its
   own, which the browser links in the middle of the game, on the way to the first seed that throws one (`light-6`).

Accepted when: tests for 2 to 7 where a test can decide; `cargo test -p ts_i18n`, then `cargo test -p ts_ui -p ts_hud -p ts_story` pass; clippy natively and for wasm32 without warnings; pictures of every hint and changed screen at 1280×720, 1920×1080 and 2560×1080 in
`artifacts/B3/interface/`.

## Added by the integrator at 10:15, for the repair

- `ts_contracts::SaveTrouble` exists and `ts_net` writes it (contract request 1); ambushes stop after the ending (3) and the very first saved
  games can be read (4). Use the type of the contracts and delete the stand-in in `crates/ui/src/trouble.rs`.
- `ts_core::Settings::learnt` exists (contract request 2): keys of the hints that this player does not need any more. `ts_hud` reads and writes
  it through `Options`; `ts_net` stores it by itself. The rule of the 300 seconds can go.
- Times and distances of the hints may stay in the code (finding interface-5): they belong together with their conditions, and nobody tunes
  them apart from those. Decided by the integrator.
- For pictures and for playing through do not queue for the screen: `tools/invisible.sh <command>` (see README.md in this folder).
