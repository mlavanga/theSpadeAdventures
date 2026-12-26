# The app on a phone or tablet

The app is one file, `dist/TheSpade-android.apk`: 64-bit ARM, Android 9 or newer, nothing else to install, no internet needed.
It asks for no permissions and keeps its saved game on the device.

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
| `INSTALL_FAILED_UPDATE_INCOMPATIBLE` | The older version was made on another computer: `adb uninstall thespade.adventures` (its saved game goes too), then install again |
| `INSTALL_FAILED_USER_RESTRICTED` | Xiaomi: switch on *Install via USB* in the developer options (*Installa tramite USB*), or take the way without a cable below |
| It waits | The phone shows a question of *Play Protect*: *More details → Install anyway* |

If the game misbehaves, `adb logcat -d -t 3000 > thespade-log.txt` keeps what the phone knows about it. `adb shell am force-stop thespade.adventures` ends the
game, `adb uninstall thespade.adventures` removes it with its saved game.

## 2. Without a cable (the tablet)

1. On the laptop: `python3 -m http.server 8090 --directory /home/mea/Documents/amazing_game/dist`. Everybody in the home network can load what is in that
   folder for as long as this runs: end it with Ctrl+C afterwards.
2. On the tablet, in the browser: `http://<address of the laptop>:8090/TheSpade-android.apk` (`ip -4 addr` shows the address, today 192.168.0.107).
3. Open the file. Android asks whether this program may install apps (*Installa app sconosciute*): allow it, go back, install. Xiaomi shows a warning with a
   countdown first, *Play Protect* perhaps another one: *More details → Install anyway*.

Or with adb over Wi-Fi: *Developer options → Wireless debugging → Pair device with pairing code* shows an address and a code; then `adb pair <address> <code>`,
`adb connect <address on the page before>`, and the commands of part 1.

*What has been tried: every command of part 1 on a virtual phone with Android 16. The names in the settings of Samsung and Xiaomi are from memory; they may
differ a little on your devices.*
