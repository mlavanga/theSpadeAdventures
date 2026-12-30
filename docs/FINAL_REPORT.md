# Final report

**TheSpade Adventures**, 27 December 2026. Version 1.0.0 is the release candidate of the plan (tag `v1.0.0-rc1`); version 1.0.1 came out of its trials on other systems on the same evening. The requirements are in `videogame_specs.md`, the proof for every
sentence of them in `docs/SPEC_COMPLIANCE.md`.

## How to start it

The finished packages for Linux, Windows, macOS and Android are on GitHub, and the unsigned app for iPhone and iPad: <https://github.com/mlavanga/theSpadeAdventures/releases/latest>. The same files lie in `dist/` of the owner's folder, which git
ignores.

| Where | How |
|---|---|
| Linux, window of its own | `dist/TheSpade-linux/thespade`, or a double click on it |
| Every computer, tablet and phone at home, in the browser | `dist/TheSpade-linux/thespade-server`, then `http://localhost:8080` on the same computer and the address that it prints on all others. Safari was tried only by a script, an iPhone or iPad not at all: see below |
| Another Linux computer | download or copy `TheSpade-linux.tar.gz`, unpack, start as above. It needs a system from 2022 or later (glibc 2.34: Ubuntu 22.04, Debian 12, Fedora 35) and no build tools |
| Windows 10 or 11 | download or copy `TheSpade-windows.zip`, *Extract All*, double click on `thespade` or `thespade-server` |
| Phone or tablet with Android 9 or newer and Vulkan | since 29 December from [Google Play](https://play.google.com/store/apps/details?id=thespade.adventures.app). Without it: open <https://github.com/mlavanga/theSpadeAdventures/releases/latest> on the device and tap the `.apk`, or with a cable `adb install -r dist/TheSpade-android.apk`. All ways: `docs/PHONE.md` |
| Mac with an Apple processor and macOS 14.2 or newer | `TheSpade-macos.tar.gz` from the release, made and tried on a Mac at GitHub: unpack, double click on *TheSpade Adventures*, then *System Settings, Privacy & Security, Open Anyway* |
| iPhone, iPad | with Apple for review since 29 December (sent again on the 30th with the recording and the answers that Apple wanted), and in the App Store by itself after that. The file is made on a Mac at GitHub (`dist/TheSpade-ios-unsigned.ipa`), and a registered developer signs it: `plan/batons/4-app-store.md` |
| From the source, on every system | `README.md`, *Build it yourself* |

## What the game is

One forest of 700 m without a loading screen, with five zones and 22 places, crossed on vines or on foot. Four heroes, each with two weapons and two superpowers that
grow twice. A village with the three heroes who were not chosen and with Mirta, their quests and gifts. Two monsters, two robots, two trolls, and three lords with fights in
three phases. A map, journeys by one click, altars, one saved game with a backup copy, three difficulties. In Italian, English and Spanish, with keys, mouse, trackpad or
fingers.

## Measured on the laptop it was built on

ThinkPad with an Intel UHD 620 (no graphics card of its own), mains power, cooled down before the first run, nothing else running, 27 December, 13:39 to 14:12.

| | Result | Limit |
|---|---|---|
| Chrome, full screen, quality *Automatica* | 59.6 pictures a second, 95 % within 18.9 ms, 99 % within 21.0 ms, longest 45 ms | at least 55, 22 ms, 33 ms, 100 ms |
| Brave, the same way | 58.9 pictures a second, 95 % within 19.1 ms, longest 37 ms | |
| Chrome in the heaviest scenes after 20 minutes of full load: the three lords, the strongest superpowers of all four heroes among enemies | 47 to 58 pictures a second, 95 % within 25 ms, longest 46 ms | none |
| Chrome at all 22 places, and on a journey of 48 s by one click | 50 to 60 pictures a second; journey 58.4 | none |
| Title in Chrome with an empty / a full cache | 12.5 s / 5.9 s | 20 s / 8 s |
| Program for the browser, packed | 16.9 MB | 18 MB |
| Memory of the tab in Chrome (version 1.0.1) | an hour of play with four times *load again*: at most 864 MB, also while it loads. Two hours in one go: at most 814 MB, and the same average at the end as after the first half hour (746 MB) | 1.2 GB |
| Desktop program | 59.2 pictures a second, 95 % within 17.0 ms, 99 % within 34.3 ms; 51 a second right after the start, 60 from then on | 60 |
| Firefox | 53.7 pictures a second, 95 % within 33.0 ms | none |
| Galaxy S26 Ultra, 26 December, an earlier state | 60 pictures a second, 95 % within 18.6 ms | |

## What was checked, and how

- **Gates:** `cargo xtask ci`, 96 steps: lint, the tests of every part, which part may know which, licences, texts, every vine played in both directions.
- **Played by a script** with real key, pointer and touch events, on 27 December: from the title to the ending in Chrome in English, in Brave in Spanish and with the desktop
  program in Italian, each with another hero; up to the first lord and the return after a lost graphics card in Firefox; up to the first lord in GNOME's WebKit, the engine of Safari; over the home network, as a second device would, up to
  the saved game; by touch at the size of a phone, of a tablet and of half a screen. The other two lords were fought to the end by keys alone. Test hooks shorten what would take an
  hour: they call the enemies that a quest asks for, bring the hero near the next Seed, and give him level 14 for the lord (12 for the other two). Everything else goes through keys,
  pointer and fingers.
- **In pictures:** the three lords in their arenas, all six enemies, every hero with every weapon and power, all 22 places.
- **Disturbed on purpose** (`node e2e/chaos.mjs`): a minute of random keys, clicks, drags and wheel, windows from 400 x 300 to 2560 x 1440, the keyboard lost to another
  window and another tab, the server away and back, the page loaded again. The game went on every time, and nothing that had been saved was missing.
- **The saved game:** 12 000 single wrong bits, files cut short, emptied, from a newer version or with foreign tables, a disk that fails for a moment or for good, a full disk, and 1 000
  writers killed at a random moment. The game was there every time, at worst as it had been saved one step before.
- **Strange requests to the server:** foreign names, paths that lead out of the folder, two devices at once.
- **The app:** whole trials by touch on virtual devices of the size of a small and a large phone and of a tablet, with Android 15 and 16: the home key, the back key, a locked
  screen, a phone call, the process ended by the system, a new version over the old one. On 26 December an earlier state ran for seven and a half minutes on a real Galaxy S26 Ultra.
- **A borrowed phone:** the script that will try the owner's phone (`e2e/touch/phone.mjs`) was itself tried on a virtual one that held a saved game: that came back the same, byte
  for byte, also when the script was stopped in the middle of a fight.
- **On computers of GitHub**, with the packages as everybody downloads them (`.github/workflows/try.yml`), and on two virtual devices of Apple (`ios.yml`): see the next table.
- **Ten judges** who had built nothing looked at code, pictures, films and numbers. In the first round, on the morning of 27 December, three accepted the game and seven did not. Of their 64
  findings none kept the game from being played, and eight were serious: one damaged letter could make a saved game unreadable for good; the view never turned to the enemy in an
  ordinary fight; the village promised things that nobody could see; a font without its licence was in every program; two faults of the script for the owner's phone; and two
  missing measurements. All eight are repaired. The judges of eight fields looked again at version 1.0.0 in the afternoon, and all said *pass*. What is left is small and stands in `docs/BACKLOG.md`.

## What was tried only from afar, or not at all

| | State |
|---|---|
| Windows | The package of version 1.0.1, as everybody downloads it, was started by a script on three Windows computers at GitHub (Windows Server 2025), in its own window and in Edge: from the title through menu, hero and difficulty into the forest, the hero runs, the pause opens, the game saves and closes. They have neither a graphics card nor sound, so speed and sound on Windows are unknown, and no person has played there. Version 1.0.0 failed on the slower of these computers: its pictures piled up until the memory was full, which is repaired |
| macOS | The package was made on a Mac at GitHub (macOS 26, Apple processor) and started there by the same script: server, title, menu, hero, difficulty, forest, running, pause, saving and closing. That Mac is a virtual one, so speed and sound are unknown, and no person has played there. On 29 December it did so once more, and then version 1.0.2, in its window and in the next Safari. In Safari 27.2 on that Mac a script went the same way four times on 29 December and once played on for ten minutes, without a fault; on 27 December the game had ended there, most likely because of the trial itself (last row of `docs/BACKLOG.md`). GNOME's WebKit, the same engine on Linux, plays it too. |
| iPhone, iPad | Made and played on a Mac at GitHub, by touch in the simulator: an iPhone 17 Pro and an iPad Pro 13" with iOS 26.5, sixteen steps each from the title to *Continua*, without a fault. The file for real devices was made as well, but no real device has started it yet: that needs the signature of a developer. Speed, sound and heat are unknown, and fights and quests were not played there |
| WebGPU | Not part of this version: the game uses WebGL2 everywhere. The higher marks that the plan wants for strong computers with WebGPU were therefore not judged |
| A second Linux computer | An earlier package ran there for a few minutes on 26 December. Versions 1.0.0 and 1.0.1 have not been there: the computer has been out of the network since |
| Sound | Measured (levels, gaps, loops), never listened to by a person |
| A real tablet, a phone with another graphics chip | Tried only on virtual ones |

## Known limits

- "Extremely realistic" ends where a graphics chip of 2017 does: one sun with one shadow map, water that mirrors sky and trunks but neither leaves nor heroes, no light that goes
  from leaf to leaf.
- The judge of the pictures gave 3.8 of 5 points on average for this laptop, and nothing below 3.5. The plan asks for 3.0 and nothing below 2.
- There is no reserve of speed in Chrome on this laptop. When it is hot, *Automatica* shows fewer pixels or a shorter view.
- The three lords share the bodies of large enemies, with colours, size, signs and fights of their own.
- On a screen of 75, 90, 100, 120, 144 or 165 Hz pictures come unevenly unless the computer is strong. At 60 Hz they do not, and the guide says how to set that.
- On *Medio* somebody who is new to such games loses more than half of the ambushes. *Facile* is chosen at first, and there everybody wins.
- A trunk may stand right before the camera for up to 1.3 s.
- In a fight the view turns after the enemy, but gently: after a leap over the hero he is out of the picture for up to about three seconds. An arrow at the edge shows where he is, a
  star when he is about to strike.
- Everything else that is known: `docs/BACKLOG.md`.

## What was left for later, and what would come next

By the owner's decision of 23, 24 and 26 December, with their assignments ready in `docs/workflow/full/round-2.json` to `round-4.json`: bodies of their own for the three lords,
three more enemies (Troll di Pietra, Pianta Carnivora, Torretta Laser), things worth finding, Mirta's own body, hair and cloth that move, music for every place, better light
through WebGPU for strong computers, https.

**The stores, 29 December:** the game is public on [Google Play](https://play.google.com/store/apps/details?id=thespade.adventures.app) (the first entry, of 27 December, could only be seen by one organisation). The app for iPhone and iPad waits for Apple's review, the one for the Mac for its signature
(`plan/batons/4-app-store.md`). What would come next: somebody who plays in Safari and listens to the sound, a Windows computer with a graphics card, and a week of play by real people.
