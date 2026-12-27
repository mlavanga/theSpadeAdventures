# ADR-003: the game speaks Italian, English and Spanish

- **Date:** 2026-12-27. **Status:** accepted. It replaces "every text is Italian" of plan §5.13 and requirement 8 only in so far as Italian is now
  one of three. The owner asked for it on 26 December 2026: "the new apps version should have an italian, english and spanish version selectable
  in the menu".

| # | Decision | Why |
|---|---|---|
| 1 | Italian stays the original. The others have the same names of texts with the same values. `docs/design/terms.md` has one name for each thing | One list to keep. A text that is missing somewhere fails a test of `ts_i18n` instead of leaving a hole on the screen |
| 2 | All three are in the program of every platform: 40 KB each, read when somebody asks for the first text | No download, no folder that could be missing, and the choice acts at once |
| 3 | Until the player chooses, the game speaks as the device, the page as the browser asks for. Any other language becomes English | Most players never open the options. Italian by itself would stop whoever has never heard a word of it |
| 4 | *Opzioni → Lingua*, a section of its own. The choice belongs to the options and is stored with them (`Settings::language`, nothing until then). Saved games need no new version | The section *Gioco* is full: a phone shows four rows. Whoever ends up in a foreign language looks for a word that he knows, so the row is called "Lingua · Language" and each language has its own name |
| 5 | A change acts at once and everywhere: `ts_app` tells `ts_i18n`, the pages draw themselves anew, `ts_hud` hangs up the whole display anew | Whoever remembers what he has written would need a way to translate it, and one that is forgotten leaves Italian words on an English screen. Tests compare every page and the display with what they say if they have never spoken anything else |
| 6 | The page of the browser has its texts in all languages in itself, and remembers the last choice of the game for its next start | It speaks before the game is there, and also when it never comes |
| 7 | The window of the server speaks the language of its computer (`bins/thespade-server/texts`; `THESPADE_LANGUAGE` chooses another one). Packages have instructions and guide in all three. The names of files, the starter *Gioca nel browser* and the comments in the configuration stay Italian | First it was all left Italian, because whoever sets up the server lives in the house of the owner. But the repository is public, and three texts cost little. Tests compare them with each other and with the names in the game |

**Every text has room in every language.** The tests that lay out all pages and the display on the screens of phones, tablets and computers run once more in
English and in Spanish, and so do the limits for what people say. Letters: Cantarell has all that the three need, also a test.
