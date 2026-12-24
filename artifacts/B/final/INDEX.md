# The base game in its final state (24 December 2026)

Code of the game: `62a8918`. A script played it with real keys and clicks (`e2e/play.mjs`), always from the title through a new game, four vines in
a row, a fight and an ancient seed to the saved game and back into it. "Ending" means that test commands brought the hero to the last two seeds and
to the Ceiba, where he planted them.

| Folder | Player | Hero | Result |
|---|---|---|---|
| `chrome/` | Chrome 155 | Ambra | 13 of 13 steps, ending included |
| `brave/` | Brave 155 | Toro | 12 of 12 |
| `firefox/` | Firefox 151 | Iara | stopped at the seed: she stood at the rim of the platform of the Ceiba, 11 m above the ground, and the script held the button for ever. The game only leads to the rim there and wants a new click. Script repaired, wish for the game noted in `docs/BACKLOG.md` |
| `firefox2/` | Firefox 151, repaired script | Iara | 12 of 12 |
| `webkit/` | WebKit 60.5, the engine of Safari, on Linux | Iara | 12 of 12, with five times the usual patience: it draws slowly here |
| `lan/` | Chrome 155 through the address of this laptop in the network | Ambra | 12 of 12 |
| `desktop/` | Desktop program, build with test commands | Zeno | 12 of 12, ending included |
| `package/` | The finished package for Linux, copied into an empty folder, started with an empty home folder | Ambra | `shots2/`: desktop program up to the title; server and Chrome from the title into the forest and to the pause menu, played by looking only; no errors on the page |

Both Linux programs ask for nothing newer than glibc 2.34 (`cargo xtask dist` looks). In a Debian with glibc 2.41 the server starts, and the desktop
program misses only the libraries of a desktop (Wayland, ALSA). Gates: `cargo xtask ci` green at 14:35; `cargo xtask platforms` green at 14:41.
Speed: `artifacts/B/round-2/INDEX.md`.
