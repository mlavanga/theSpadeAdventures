# The app on a phone or tablet

The app is one file, `TheSpade-android.apk`: 64-bit ARM, Android 9 or newer with Vulkan, nothing else to install, no internet needed.
It asks for no permissions and keeps its saved game on the device.

**The simplest way** is [Google Play](https://play.google.com/store/apps/details?id=thespade.adventures.app), where the game is since 29 December 2026.

**Without Google Play** it needs neither a cable nor this project either: open the [latest release](https://github.com/mlavanga/theSpadeAdventures/releases/latest) on the
phone or tablet, tap `TheSpade-android.apk`, allow the browser to install apps (*Installa app sconosciute*), install. If an app that was built on a laptop with
the test key is still there, remove it first: Android replaces an app only by one with the same signature. The app from Google Play has a name of its own
(`thespade.adventures.app`), so both can lie side by side, each with its own saved games.

The rest of this page is for the app that you have built yourself, `dist/TheSpade-android.apk`.

## 1. By cable, with adb

**Once, on the phone** (Samsung; Italian names in brackets):

1. *Settings → About phone → Software information*: tap *Build number* seven times (*Informazioni sul telefono → Informazioni software → Numero build*).
2. *Settings → Security and privacy → Auto Blocker*: **off** (*Blocco automatico*). While it is on, the phone refuses commands by cable. Switch it on again
   afterwards.
3. *Settings → Developer options → USB debugging*: **on** (*Opzioni sviluppatore → Debug USB*).

**On the laptop**, with the phone plugged in and unlocked:

```bash
export PATH="$PATH:$HOME/Android/Sdk/platform-tools"

adb kill-server          # stops the old daemon
adb start-server         # starts a new one
adb devices -l           # the phone has to be in this list as "device"

adb install -r /home/mea/Documents/amazing_game/dist/TheSpade-android.apk
adb shell am start -n thespade.adventures/android.app.NativeActivity
```

`-r` installs over an older version and keeps the saved game. The answer has to be `Success`. From then on the game also starts from its icon.

| `adb devices` says | What to do |
|---|---|
| `device` | Ready |
| `unauthorized` | The phone asks *Allow USB debugging?*: tick *Always allow from this computer*, then *Allow*. No question? Unplug, `adb kill-server`, plug in again |
| `no permissions` | Unplug, `adb kill-server`, plug in again |
| `offline` | Unlock the phone, `adb kill-server`, `adb devices` |
| nothing | A cable that carries data and not only power, or another port. On the phone: pull down the message about USB and choose *File transfer* |
| two devices | Name one of them: `adb -s <the number in the list> install -r ...` |

| `adb install` says | What to do |
|---|---|
| `INSTALL_FAILED_UPDATE_INCOMPATIBLE` | The older version was made on another computer or comes from Google Play: `adb uninstall thespade.adventures` (its saved game goes too), then install again |
| `INSTALL_FAILED_VERSION_DOWNGRADE` | The phone already has a newer version, and Android never goes back: keep that one |
| `INSTALL_FAILED_USER_RESTRICTED` | Xiaomi: switch on *Install via USB* in the developer options (*Installa tramite USB*), or take the way without a cable below |
| It waits | The phone shows a question of *Play Protect*: *More details → Install anyway* |

If the game misbehaves, `adb logcat -d -t 3000 > thespade-log.txt` keeps what the phone knows about it. `adb shell am force-stop thespade.adventures` ends the
game, `adb uninstall thespade.adventures` removes it with its saved game.

## 2. Without a cable (the tablet)

1. On the laptop: `python3 -m http.server 8090 --directory /home/mea/Documents/amazing_game/dist`. Everybody in the home network can load what is in that
   folder for as long as this runs: end it with Ctrl+C afterwards.
2. On the tablet, in the browser: `http://<address of the laptop>:8090/TheSpade-android.apk` (`ip -4 addr` shows the address).
3. Open the file. Android asks whether this program may install apps (*Installa app sconosciute*): allow it, go back, install. Xiaomi shows a warning with a
   countdown first, *Play Protect* perhaps another one: *More details → Install anyway*.

Or with adb over Wi-Fi: *Developer options → Wireless debugging → Pair device with pairing code* shows an address and a code; then `adb pair <address> <code>`,
`adb connect <address on the page before>`, and the commands of part 1.

## 3. Let the phone test itself

One command does everything that a computer can find out by itself. It takes about eight minutes, and the phone lies still, unlocked. If something is in the way
it says in one sentence what to press, waits, and goes on by itself.

In the main folder, `/home/mea/Documents/amazing_game`:

```bash
npm --prefix e2e ci      # once on every computer: what the scripts need

# Once, half an hour: builds dist/TheSpade-android-test.apk, the game with a door for scripts
THESPADE_KEY=artifacts/keys/thespade.jks THESPADE_KEY_PASSWORD_FILE=artifacts/keys/password.txt cargo xtask android --test

node e2e/touch/phone.mjs
```

**Both apps need the same key.** The script puts the app with the door on the phone, and at the end the app for players over it. Android allows that only if both
are signed with the same key. The app for players has the key of the game. It lies in `artifacts/keys` of the main folder, only on the laptop of the owner, never
in git. Without the two names in front, the command takes the key for trials. Then the script stops before it touches the phone, and shows the right command.

| On the phone is | What happens |
|---|---|
| no game, or the one from GitHub | The script goes on by itself. A saved game stays |
| the app of 26 December 2026, or another one with the key for trials | The phone refuses the first step. Nothing has been changed. Remove that app by hand, and the script goes on by itself: the saved game in it is gone then. Or press *Ctrl+C*, and all stays as it is |

**You prepare:** the battery at 60 % or more, power saving off, the steps *Once, on the phone* of part 1 (Auto Blocker off, then USB debugging on), and the cable.
Your own games, pictures and messages are not touched: of the log only what concerns this game is kept, and there is no picture of anything else.
The language and the options of your game do not matter: the script reads all three languages, measures with the options of a new player, and yours come back with
your saved game.

| Minute | What the phone does |
|---|---|
| 0 to 1 | Perhaps two questions: *Allow USB debugging?* and *Play Protect*. The game with a door for scripts is installed and starts for the first time |
| 1 to 3 | Zeno stands, runs, swings from vine to vine and fights, while the script counts the pictures; it touches the menus like a finger |
| 3 | Home key and back, the back key, a finger on the stick; Android ends the app, *Continua* brings the same place back |
| 3 to 8 | The same at *Bassa*, *Media* and *Alta*; map, sheet and options; then it plays on, to see whether heat makes it slower |
| At the end | The app for players replaces the one for scripts and opens. A report stands in the terminal; the folder of the report also has the pictures |

*Ctrl+C* stops it at any time and puts the saved game and the settings back. The app with the door stays on the phone then, and the end of the report shows the
command that puts the one for players over it. `--minutes 5` makes it shorter: the most important comes first.

**Your saved game** waits inside the app while the script plays, and goes back at the end. As soon as the app with the door is there, a copy also goes to the
laptop, into the folder of the report: `artifacts/phone/<time>/saved-game`. Without a whole copy nothing is played. Nobody reads or shows what is in it. Should
the saved game ever not get back, the end of the report says so, with the command that puts the copy on the phone:

```bash
node e2e/touch/phone.mjs --give-back artifacts/phone/<time>/saved-game
```

If the script was torn off, by an empty battery for example, start it again: it gives back what it had put aside. Until then do not remove the app.

**Then you play**, without the cable if you like:

1. *Nuova partita*, any hero. Left thumb to run, right thumb to look around. Climb the ladder at the first tree, catch four vines in a row.
2. Fight with the large button, both powers and the dodge; change the weapon. Then open the map, tap on a place and let the hero go there.
3. Turn the phone round so that the hole for the camera is on the other side. Lock it, unlock it. Let somebody call you. Try the loudspeaker and headphones.

**You tell us:** Where did it jerk? What did you press by mistake, or not hit at once? What did a thumb cover, what was too small to read? Did the phone get
warm? What did you look for and not find? One word for each is enough.

**Undo everything:** hold the icon of the game, *Uninstall* (or `adb uninstall thespade.adventures`); its saved game goes too. *Developer options*: *USB debugging*
off, and *Revoke USB debugging authorisations* (*Revoca autorizzazioni debug USB*) if this laptop is not to be trusted any longer. *Auto Blocker*: on. The script puts back
by itself what it changes (the screen that stays on at the cable), and a game that you had saved before.

## 4. What came out on the Galaxy S26 Ultra

26 December 2026: SM-S948B, Android 17, Adreno 840, screen 2340 x 1080 at 60 and 120 Hz. The script played for seven and a half minutes over Wi-Fi.

| | Result |
|---|---|
| Pictures a second | 60 standing, running, swinging (8 vines) and fighting, 95 % of them within 18.6 ms, the longest one 36 ms. The same at *Bassa*, *Media* and *Alta*, and after seven minutes |
| Start | 2.2 s until the title, the second time 1.9 s |
| Memory | 1.4 to 1.6 GB, 0.9 GB of it for graphics |
| Heat | battery from 27.8 to 28.6 degrees; Android never slowed the phone down |
| By touch | menus, new game, stick, ladder, vines, fight, map, sheet, options, back key, home key and return, *Continua* after Android had ended the app |

Two things had to be repaired for it:

- **The game ended three seconds after the start.** The driver of the Adreno 840 gave up when the engine let the graphics chip sort out by itself what is in the
  picture. The app now asks only for what the version for WebGL2 needs as well (`crates/app/src/android.rs`). A phone without Vulkan gets a message that says so.
- **It used 1.4 GB for graphics alone**, because *Automatica* went up to the highest step. Phones and tablets now stop at *Alta* (`handheld` in
  `assets/data/graphics.ron`), and meshes lie in blocks of 64 MB instead of 512 (`crates/render/src/lib.rs`).

`adb devices` can also show the phone without a cable, over Wi-Fi. Then `adb -e` means the phone and not the virtual one: scripts always name the device
(`-s emulator-5554`).

## 5. Version 1.0.0 on virtual devices

27 December 2026, on the laptop, with the app of the release built for its processor. No real phone has seen this version yet. Version 1.0.1 from the same evening is the same game on a phone, so only the update to it
was tried.

| | Result |
|---|---|
| Android 15, phones of 1440 x 3120 and 720 x 1480 and a tablet of 3200 x 2136; Android 16, a phone of 1080 x 2400 | start, menu, heroes, new game, running by touch. Home key and return, a dark screen, the back key: the pause and the same place each time, and the saved game is up to date. Android ends the app: *Continua* at the same place. No sound in the background |
| All pages and ways by touch: the large phone as Ambra, the tablet as Toro, the small phone as Iara | moving, looking, a tap on the ground, both weapons, the leap aside, the talk with Mirta, climbing, four vines, a flask, a fight, a Seed, map, sheet, options, a journey by one tap, *Salva*, *Continua*, a defeat: all 24 steps passed |
| A call comes | with the ringer on the game pauses about 3 seconds after the phone begins to ring. On a silent phone it goes on while it rings and pauses 1 to 2.5 seconds after the call is taken. The place stays the same |
| Version 1.0.0 over 0.9.0, and 1.0.1 over 1.0.0 | the app is replaced and the saved game stays: same hero, level, place and forest |
| First start (0.9.0) | an English device gets English, one from Mexico Spanish, one from Switzerland with Italian Italian, a German one English. *Opzioni → Lingua* changes it at any time |
| A tablet that stands upright (0.9.0) | the game lies in the middle and keeps its shape, with black above and below, until somebody turns the tablet |
| Google Play (0.9.0) | the bundle passes Google's own check. A phone would load 48 MB and get the same files as from GitHub |

*Not tried on a real device: a tablet, a phone with another graphics chip, a real call, headphones, the game in the browser of a phone. The names in the settings of
Samsung and Xiaomi are from memory; they may differ a little on your devices.*
