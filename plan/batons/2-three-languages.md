# Baton 2: Italian, English and Spanish

**The owner's words** (26 December 2026): "the new apps version (at least apk and the app store one) should have an italian, english and spanish version selectable in the menu."

**Goal.** The player chooses *Italiano*, *English* or *Español* in the options, everything on the screen changes at once, and the choice is kept. All versions get it (app, desktop, browser),
because they share the code. Italian stays the language of the specification (Plot 7) and of the trials.

**Read first:** `plan/batons/README.md`, `CLAUDE.md`, `crates/i18n/src/lib.rs` (its head says how texts work), `crates/i18n/src/lint.rs`, `docs/design/adventure.md` (voices of the people),
`crates/ui/src/options.rs`, `crates/hud/src/lib.rs`.

**Before you begin:** Q1 of baton 1 owns `assets/i18n/it` and the playing script. Wait until it is joined.

## State

**Built in the night to 27 December 2026.** How it works and how a fourth language is added is in `docs/adr/ADR-003-three-languages.md`. What differs from the design below:

- The choice is in a section of its own, *Opzioni → Lingua* (`Section::Language`, the last one, called *Language* and *Idioma* by the other two). The section *Gioco* has no room for a fifth row on a phone.
- A device that speaks none of the three gets English, not Italian. If a computer says nothing at all about its language (`C`, `POSIX`), the game speaks Italian.
- Programs with test hooks always start in Italian on the desktop and in the app. In the browser the scripts ask for `it-IT` (`openBrowser`).
- A page in the browser remembers the language that was chosen last (`thespade-language` in the storage of the browser), because its first messages come before the game knows the saved options.

**Seen on 27 December** in Chrome at 1280 x 720: every page of the menu, the village with the first quest, sheet, map, keys and saving in English and in Spanish, and the change of the language in the running
game once around all three (`node e2e/play.mjs --language en`, step `lingua`). At the size of a phone, by touch: menu, heroes, first talk, map, sheet, options, saving in both
(`node e2e/touch/play.mjs --language es --screen phone`). Pictures: `artifacts/full/languages/seen/` and `touch/`.

Left over:

- Since 27 December the window of the server, the instructions in the packages and the guide of the player speak all three as well (`GUIDE.md`, `GUIDA.md`, `GUIA.md`). Only the comments in the configuration and the name of the starter file are still Italian.
- The app for Android could name its languages to the system (`res/xml/locales_config.xml`), so that they can be chosen there as well: goes with target API 36, baton 3.

## Design

1. **`ts_core`:** `enum Language { It, En, Es }` with `ALL` and `key()` (`it`, `en`, `es`). `Settings.language: Option<Language>`, `None` until the player has chosen. An older saved
   setting without the field must load (`#[serde(default)]`, as for the others). Add it to `newer()` in `ts_net`, and a sample to the tests of `ts_save`.
2. **`ts_i18n`:** the lists of files per language, one lazily built set for each, `speak(Language)` and `language()` (an atomic number). `text()` and `fill()` keep their signatures, so no caller changes.
   A text that is missing falls back to Italian, but a test forbids it. Numbers: comma in Italian and Spanish, point in English.
3. **Tests in `ts_i18n`:** all three languages have the same names; the same values (`{ $eroe }`) in every text; no Italian text copied unchanged by mistake (with a short list of names that are the same); the lint
   for texts in the code stays.
4. **At the start:** the stored choice, otherwise the language of the device, otherwise Italian. Browser: `navigator.language`. Desktop: `LC_ALL`, `LC_MESSAGES`, `LANG`. Android: `AConfiguration_getLanguage`
   through `AndroidApp::config()` of the crate `android-activity`, which is there already. No new library.
5. **Options:** a new first row *Lingua · Language · Idioma* in the section *Gioco*, with the names *Italiano, English, Español*, which are never translated. `Choice::Language` in `crates/ui/src/options.rs`.
   Whoever cannot read the present language has to find it: a small globe or the three letters `IT EN ES` also in the main menu.
6. **Display:** when the language changes, take the display down and hang it up again (`Display` is its root, then the systems that forget: `notes::forget`, `task::forget`, `hints::begin`, `goal::forget`). Look for
   texts that are remembered in a `Local` or a resource.
7. **Page of the browser** (`web/index.html`, `web/boot.js`, `web/404.html`): the messages before the game runs (browser too old, no WebGL, "Scarico il gioco…") in three languages, chosen by the same rule. The page may not
   ask for anything over the network that it did not ask for before. `bins/thespade-server/page-tests/page.test.mjs` expects `<html lang="it">`.
8. **Privacy** (needed by both stores): one more entry on the page *Riconoscimenti* (`crates/ui/src/pages/lists.rs`, line 270): the game collects nothing, sends nothing, and the saved game stays on the
   device (in the browser version: on the computer with the server).

## The translation

- One agent for each language, who writes like a native speaker for players of about 12 and older, then a second one who reads only the result beside the Italian text. Not word by word: Mirta, the guardians, the
  forest and the lords speak differently (`docs/design/adventure.md`).
- **A list of terms first**, fixed for both languages before anybody translates: Linfa, liana, seme antico, altare, incarico, scheda, Signori della foresta, the names of places, weapons and powers.
  Names of the enemies are translated if they mean something (Giaguaro d'Ombra → Shadow Jaguar → Jaguar de Sombra). Mapinguari, Colosso and the names of the heroes stay.
- Informal "tu" becomes "tú" in Spanish (Spain and Latin America both understand it; no "vosotros"). English: British or American, but only one of them.
- Gender: Italian says *caduta/caduto* depending on the hero (`{ $eroe -> … }`). English needs no such choice, Spanish sometimes does.
- Texts must fit where the Italian ones fit. Spanish is about as long, English shorter.
- Keep the spaces that hold a number and its unit together (`\u{a0}`), and the comments in the files.

## Traps

- **The scripts read the Italian texts.** Playwright's Chrome says `en-US` unless told otherwise. `openBrowser` (`e2e/tools/browser.mjs`) has to ask for `it-IT`, the emulator for `it`, or every play-through breaks.
- `crates/i18n/src/lint.rs` looks for texts that nobody uses in the Italian files. The other two must not need a list of their own.
- `ts_core` belongs to the integrator: one field, no other change there.
- Whoever changes `GUIDA.md` or `leggimi.txt` changes their two neighbours as well: tests compare form, names and numbers.

## Done when

- The language can be changed in the main menu and in the pause of a running game, on a screen of a phone and of a desktop, without a restart, and it is still there after a new start.
- `cargo test -p ts_i18n` proves that nothing is missing in any language. Clippy, tests and fmt of all changed crates are clean, and the quick gates are green.
- Pictures of title, menu, options, hero choice, a conversation, the map, the sheet, a hint and the display in each language at 832 × 384 (phone) and 1920 × 1080, looked at one by one: nothing cut
  off, nothing on top of something else.
- An ADR notes the owner's decision, `CLAUDE.md` rule 5 and `docs/ARCHITECTURE.md` (row "Text, language") say how the next language is added.
- The playing script goes through in Italian as before, and once from the title to the first fight in English and in Spanish.
