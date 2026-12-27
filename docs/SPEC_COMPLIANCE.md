# The game against the owner's requirements

One line for every sentence of `videogame_specs.md`, with what proves it. The numbers P1 to S7 are those of `plan/videogame_plan.md` §3.

**State: 27 December 2026, the finished full game.** The tests named here exist (checked by a script) and run in the gates (`cargo xtask ci`). The speed was measured on the same day, alone on the
cooled laptop on mains power.

## Prerequisites

| # | Requirement | How the game answers it | Proof | State |
|---|---|---|---|---|
| P1 | A game in the browser, served on the network | `thespade-server` serves page and program on port 8080 to this computer and to every other one at home. It prints the addresses | Tests `files_come_with_the_right_labels`, `addresses_are_those_of_a_network` (`bins/thespade-server`); `e2e/play.mjs --lan` plays from the address in the home network, as another device would: 16 of 16 steps, from the title to the saved game. *Continua* and the question about a second device (step `two-devices`) were tried at the local address only | met by the base game |
| P2 | Think about playing locally on this laptop; it should feel like a PlayStation or Xbox | Both ways exist: a window of its own (`avvia`) and the browser. Title, choice of the hero, pause and options work like on a console: no page to scroll, everything with arrows and Enter or with the pointer | `docs/adr/ADR-001-base-game.md` (measurements that led to it); tests `a_new_game_with_the_keyboard_only`, `a_new_game_with_the_pointer_only` (`crates/ui`) | met |
| P3 | A database with a configuration file, one saved game | SQLite with room for exactly one game (`the_database_has_no_room_for_a_second_game`), a backup copy beside it, `config/thespade.toml` | 38 tests in `crates/save`, 38 in `bins/thespade-server`, 26 in `crates/net`: among them `a_write_that_was_interrupted_leaves_the_old_game`, `damaged_data_gives_way_to_the_backup_copy_and_is_reported`, `no_single_bit_stops_reading_or_saving`, `the_first_start_makes_the_file` | met |
| P4 | Easy to move with trackpad or mouse; Enter is the main action or attack; superpowers with Tab or Shift; a list of the superpowers | Click where the hero should go, also up into the trees: he takes the vines by himself. Enter does what stands on the screen (attack, talk, climb, let go). Tab and Shift are the two superpowers. The list is in the menu under *Superpoteri* and in `GUIDA.md` | `the_course_can_be_played_with_the_pointer_and_enter`, `clicks_alone_lead_from_platform_to_platform` (`crates/player`), `the_default_scheme_is_the_one_of_the_plan` (`crates/input`), `the_guide_lists_every_superpower` (`crates/ui`) | met. Nobody has played with the real trackpad yet but the owner |
| P5 | A repository that can be used again, on any system | Rust and one tool (`cargo xtask`) for everything, no shell scripts to build it. Packages for Linux and Windows, an app for Android; on a Mac it is built with two commands (`README.md`) | Linux: played on one laptop (Fedora) and started in an empty container; the package of the base game was looked at for a few minutes on a second one (Ubuntu 22.04). Android: played on a Galaxy S26 Ultra and on virtual devices of the size of a phone and a tablet. `cargo xtask platforms` compiles it for Windows and macOS; `.github/workflows/ci.yml` for all three systems | Linux and Android played, Windows built but never started, macOS only compiled |
| P6 | Looks like CGI, but is fluid and answers at once; adapts to the computer | A quality that watches the time of every picture and changes pixels first, then the forest (*Automatica*), or a fixed level | `this_laptop_keeps_the_whole_forest_and_comes_to_rest`, `every_overload_is_answered_within_half_a_second` (`crates/quality`); measured on 27 December in Chrome at 1280 x 720 and more: 59.4 pictures a second, 95 % within 19.1 ms, longest 43 ms; desktop program 59.1, 95 % within 17.0 ms | met |
| P7 | A fast language: C++, Go or Rust | Rust for everything, engine Bevy 0.20.1 | the repository | met |

## Plot

| # | Requirement | How the game answers it | Proof | State |
|---|---|---|---|---|
| S1 | A role-playing game in which one character explores a fantastic world | Levels, superpowers that grow at level 5 and 10, a village with people, quests, gifts that last, a map, altars, and a story with an ending | `crates/quests` (28 tests), `crates/story` (47), `heroes_grow_with_every_level`, `all_powers_grow_at_level_five_and_ten`; every part of the way from the title to the ending, played by script with real keys and a real pointer on 27 December in Chrome (English, as Ambra), in Brave (Spanish, as Iara) and in the desktop program (Italian, as Toro), with `e2e/play.mjs --ending`; up to the first lord in Firefox and in WebKit, the engine of Safari. The test hooks shorten the way there: they raise the hero to level 14 before the lord, and set him down before the arena, at the other two Seeds and at the great Ceiba. Those ways are checked by the tests of `crates/routes` and `bins/thespade`; nobody has played the game from start to end at one go without the hooks | met |
| S2 | Choose among 4 characters, one plays at a time | Ambra, Toro, Iara, Zeno. Whoever is not chosen stands in the village and gives quests | `everybody_has_a_name_and_a_description`, `whoever_was_not_chosen_stands_in_the_village` | met |
| S3 | Two weapons and two spells for each | 8 weapons, 8 superpowers | `every_weapon_defeats_a_standing_enemy_in_a_plausible_time`, `every_power_costs_energy_once_and_recharges`, `fights_are_as_hard_as_the_plan_wants` (every weapon against every kind) | met |
| S4 | The Amazon forest with vines; jump from tree to tree as in Avatar | Platforms in the crowns, joined by vines that swing by the laws of a pendulum; catch, swing, let go, land, four in a row | `every_vine_carries_the_hero_both_ways_by_click_on_facile` (and by keys, and on Medio), `whoever_lets_go_in_the_good_moment_flies_farther_and_higher` | met |
| S5 | At random monsters, robots and trolls attack; easy is the default, average and difficult can be chosen | An own table for every place, difficulty and level. Two monsters (Ragno Tessitore, Giaguaro d'Ombra), two robots (Drone Segatore, Sentinella Trivella), two trolls (Troll di Fango, Troll delle Radici), and three lords who wait in their arenas (Mapinguari, Colosso Disboscatore, Re della Fangaia). Facile is set at the start; the difficulty changes in the options at any time | `the_shares_are_those_of_the_table`, `ambushes_come_as_often_and_as_large_as_the_difficulty_says`, `a_higher_difficulty_is_harder_in_every_way`, `a_whole_fight_has_every_phase_every_call_and_every_opening`; all three lords fought in the real program from the warning to the saved victory | met |
| S6 | Move freely through a magic world as in World of Warcraft, stable and fluid in the browser | One forest of 700 m without loading screens, with 22 places. What lies ahead is built a little in every picture. A click on the map or the compass sends the hero there | `at_full_speed_there_is_never_a_hole` (`crates/world`), `every_place_can_be_reached_by_vine_and_climbed` (`crates/routes`), `from_every_altar_the_next_goals_are_reached_on_foot` (`bins/thespade`); 59.4 pictures a second in Chrome on 27 December; 58 in the water, 55 to 58 against a lord. Mistreated for a while (random keys, windows of every size, the server away) it goes on (`e2e/chaos.mjs`) | met |
| S7 | In Italian and extremely realistic | Every text is written in Italian first and comes from `assets/i18n/it`; a test refuses text in the code. English and Spanish came later as a choice, by the owner's wish of 26 December | `no_text_is_written_in_the_code`, `every_text_that_the_game_asks_for_exists`. An independent review of 1386 pictures of the finished game on 27 December gave 3.75 of 5 on average over the eight lines of the rubric (plan §7.2), none below 3.5; it looked at the usual quality (T0), because the higher one for WebGPU was put off | Italian met. "Extremely realistic" has a limit: it runs in a browser on a laptop without a graphics card of its own. Forest, light and heroes come as near as that allows; they do not look like a film |

## Added by the owner on 24 December

| Requirement | Answer | State |
|---|---|---|
| The repository at `github.com/mlavanga/theSpadeAdventures`, small, with a README that explains how to build it, run it and serve it | done, `README.md`; also how to play by only copying a package | met |
| An app for Android with buttons on the screen, tested for phone and tablet | `docs/PHONE.md`: how to install it, and what was tried. 60 pictures a second on a Galaxy S26 Ultra, everything by touch; whole trials on virtual devices of the size of a phone and a tablet | met; the owner tries a tablet |

## Added by the owner on 26 December

| Requirement | Answer | State |
|---|---|---|
| Italian, English and Spanish, to be chosen in the menu | *Opzioni → Lingua*, in every version; at its first start the game speaks as the device does. S7 asks for Italian: it stays the original. `docs/adr/ADR-003-three-languages.md`; `every_language_has_the_same_texts_with_the_same_values` and its neighbours (`crates/i18n`), the tests of all pages and of the display run in each language | met |
| Google Play: free of charge, `thespade.adventures` | the bundle that Google asks for (`cargo xtask android --bundle`), a key of its own, texts, answers and pictures for the store page in three languages (`store/`, `store/pictures.mjs`). The upload is up to whoever owns the account | ready to be uploaded |
| Releases of the `.apk` in the public repository | <https://github.com/mlavanga/theSpadeAdventures/releases>: version 0.9.0 since 27 December, signed with the key of the game, loaded again without an account and compared byte by byte | met |
| An app for iPhone and iPad | the same program in Rust, made by `cargo xtask ios` on a Mac | not tried: nobody has a Mac or an iPhone yet |

## How it was made

| Requirement | Answer |
|---|---|
| By agents of Opus 5.6 at the highest effort, in a dynamic workflow | `docs/workflow/thespade-milestone.js` and the lists of parts in `docs/workflow/full/`. Somebody else has reviewed every part, and what they found was repaired before it was committed |
