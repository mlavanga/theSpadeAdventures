# Baton 4: iPhone and iPad, the App Store

**Goal.** The same game as an app for iPhone and iPad, tried in the simulator and on a real device, ready to be uploaded by the owner. No Objective-C and no Swift: the program is Rust.

**Read first:** `plan/batons/README.md`, `/home/mea/Documents/amazing_game/dist/BUILD_AND_PUBLISH.md` section 5, `bins/thespade-android`, `crates/app/src/{android,system,away,hole,native}.rs`,
`docs/design/touch-and-android.md`, `xtask/src/platforms.rs`. Baton 3 is the model for everything around the store.

## State

**27 December: everything that can be done on Linux is done** (part A below) and joined with the three languages. No Mac has seen it yet: nothing has been linked, started or drawn on iOS.
Next: the owner's yes, then the first run on GitHub.

Known since 26 December:

- winit 0.30.13 (window, touch: UIKit), wgpu 30 (Metal) and cpal 0.17 (Core Audio) support iOS out of Rust. The program is an ordinary one with `fn main()`, and winit calls
  `UIApplicationMain` by itself. So there is no `main.m`, and no Xcode project either.
- Linking, the simulator, signing and uploading need a **Mac**. The repository is public, so **GitHub's Macs cost nothing** and have no limit of minutes. Label **`macos-26`**: 3 cores (M1), **7 GB of
  memory, 14 GB of disk**, up to 6 hours for a job, Xcode **26.6** as default, simulators with iOS 26.2, 26.4 and 26.5 (read in GitHub's documentation on 26 and 27 December). Labels with `-large` or
  `-xlarge` cost money: never use them. `xcode-27` is an image of its own: not for us before winit knows UIScene.
- Publication goes through the account of a developer who already has one with Apple. An iPhone or a Mac of the owner: not known yet.
- **An iPhone at this Linux laptop:** `ideviceinstaller install TheSpade.ipa` and `idevicesyslog` (Fedora: `ideviceinstaller`, `libimobiledevice-utils`; `usbmuxd` is installed) do what `adb install` and `adb logcat` do. The app has to be
  signed with a certificate of the developer, and the iPhone has to be registered in their account. TestFlight needs neither cable nor registration.

### The trap with the largest consequences: Xcode 26 or 27

Apps built with the iOS **27** SDK do not start at all unless they use the *UIScene life cycle*. **winit 0.30.13 does not know it** (no word of it in its sources), so Bevy 0.20.1 does not either.

- Until April 2027 Apple accepts apps made with Xcode **26**. With it the game starts as it is. So: **build with Xcode 26.x** and upload before April 2027. `cargo xtask ios` refuses a newer one.
- After that Xcode 27 is compulsory. Then winit needs the change from <https://github.com/rust-windowing/winit/pull/4723> (backports to 0.30.x exist as pull requests of forks) or a Bevy with a newer winit. Look first at what winit has
  released by then. A patch of a foreign library is a decision for an ADR: `[patch.crates-io]` compiles the engine again for everybody, so put it only into the build for iOS.

## Steps

### A. On this laptop: done

| What | Where |
|---|---|
| The program, with the same parts as the app for Android. `cargo xtask platforms` checks it on Linux | `bins/thespade-ios` |
| "Is this a phone or a tablet?" has one answer for all parts: `ts_contracts::IS_HANDHELD` | `crates/contracts/src/touch.rs` |
| Graphics, window, safe area, pause, a message if the game cannot go on, the display stays on | `crates/app/src/ios.rs`, `chip.rs` (the limits of phones, shared with Android) |
| Description of the app, icon, start picture, privacy | `xtask/package/ios`; `tools/ios_pictures.py` draws the pictures again |
| Building and packing, `cargo xtask ios [--simulator] [--fast] [--number N]` | `xtask/src/ios.rs` |
| Playing by touch in the simulator, `node e2e/touch/play.mjs --app dist/ios-simulator/TheSpade.app` | `e2e/touch/simulator.mjs` |
| All of it on GitHub, started by hand | `.github/workflows/ios.yml` |

Decided, with the reasons in the comments there:

- **Oldest system: iOS 16.** iPadOS 15 still runs on iPads whose chip cannot compare depths, and the engine does that for every shadow.
- **No key and no button ends the game**, as Apple wants it: the menu has no *Esci*. If the game cannot draw any more, a message of the system says so and stays.
- **Sound:** the category that the system gives by itself (`SoloAmbient`): the switch for silence counts, and music of another app stops.
- **Both sides of a phone stay free** for the camera and the round corners. The line at the lower edge is thinner than the edge that the display leaves free anyway.
- **The first swipe over an edge belongs to the game**, only the second one to the system.
- **The privacy file** gives three reasons for functions that could recognise a device. Their numbers are from memory: compare them with Apple's list before the first upload.

### The first run on GitHub

1. The owner has said yes (look in `docs/STATUS.md`). GitHub offers *Run workflow* only for a file on the branch `main`.
2. Actions, iOS, *Run workflow*, or `gh workflow run ios.yml`. Two jobs run side by side and do not need each other. How long they take is not known; the limit is 200 minutes, and a
   second run finds the engine in the cache.
3. The page of the run shows every step that was played. *Pictures and logs* has a folder for each device: `NN-step.png` is what the game draws, `NN-step-screen.png` what the device shows (lying on its side),
   `NN-step.json` the state of the game, `log.txt` the log of the system, `program-N.txt` what the program said at its N-th start, `report.json` the result.

| What happens | What it means, and what to do |
|---|---|
| Linking fails with `Undefined symbols` or `framework not found` | A library wants something that iOS does not have. The message names it; `cargo tree -i <crate> --target aarch64-apple-ios` says who wants it |
| `Killed`, or the runner stops without a word while the app for devices is made | Memory. Start again with *fast*: no optimisation of the game as a whole |
| `WARNING: the app has no icon and no start picture` | `actool` has failed, and its reason stands behind it. The app works all the same |
| The simulator does not install or open the app | `log.txt`, and the reports `TheSpade-*.ips` beside it: they name the reason, such as a library that is missing |
| It opens, and no picture comes: `the game does not answer` or a failure in the state | Metal in the simulator. It can do less than any device, and on GitHub it draws on a virtual chip. `log.txt` holds the words of wgpu. The place for a limit is `graphics()` in `crates/app/src/ios.rs` |
| The app ends at its start, with `panicked at` in rodio or cpal | The virtual Mac has no sound and says so in a way that nobody expected. The place is `has_sound()` in `crates/app/src/ios.rs`: without sound the game has to be silent |
| Steps fail because time runs out | The virtual chip is slow. `--patience 8` in `.github/workflows/ios.yml`, or fewer *steps* |

### Signing and TestFlight

Not in the workflow, because it needs the keys of the developer. On their Mac, with `TheSpade-ios-unsigned.ipa` from the run. Once, on <https://developer.apple.com/account>: the identifier `thespade.adventures`
(no extra abilities), a certificate *Apple Distribution*, and a profile *App Store Connect* for both, saved as `TheSpade.mobileprovision`; and on <https://appstoreconnect.apple.com> a new app with this identifier. Then:

```bash
unzip -q TheSpade-ios-unsigned.ipa
cp TheSpade.mobileprovision Payload/TheSpade.app/embedded.mobileprovision
cat > rights.plist <<'END'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>application-identifier</key><string>TEAM.thespade.adventures</string>
  <key>com.apple.developer.team-identifier</key><string>TEAM</string>
  <key>beta-reports-active</key><true/>
  <key>get-task-allow</key><false/>
</dict></plist>
END
# TEAM is the number of ten letters and digits behind the name of the certificate: security find-identity -v -p codesigning
sed -i '' 's/TEAM/ABCDE12345/' rights.plist
codesign --force --sign "Apple Distribution" --entitlements rights.plist Payload/TheSpade.app
codesign --verify --strict --verbose=2 Payload/TheSpade.app
zip -q -r -X TheSpade.ipa Payload
```

`TheSpade.ipa` goes up with Apple's app *Transporter* (Mac App Store): drop it there, *Deliver*. After some minutes the build appears in App Store Connect under *TestFlight*, and testers of the team get it at once.
For a device with a cable the same steps with a certificate *Apple Development*, a profile *iOS App Development* that lists the device, `get-task-allow` true and without `beta-reports-active`.

These lines are written from memory and have not been tried. Every upload needs a higher number than the one before: the workflow takes the number of its run, by hand it is `--number`.
Later a second workflow can do this with *secrets* that the owner enters on GitHub. It sends the app to Apple and needs a yes of its own.

### B. With a Mac or the runner

9. Simulator: iPhone and iPad: start, title, new game, one minute of play by touch, home, back, *Continua*. The workflow does this. Pictures for the store come from here: `NN-step.png` has the size of the screen.
10. A real device through TestFlight: pictures a second, heat, sound with the switch for silence, a call, the hole of the camera on both sides.
11. Repairs. Plan for one or two rounds.

### C. The store page

Written: `store/apple/{it,en-US,es-ES}/` holds name (30), subtitle (30), description (4 000), keywords (100) and what is new, and `python3 -I store/check.py` counts the letters. `store/ANSWERS.md` has the answers for
age rating, privacy (*no data collected*), encryption (none) and the notes for the reviewer; whether the developer is a trader in the EU is the owner's decision. The page about privacy is `store/PRIVACY.md`.

Pictures: six for the iPhone (2868 × 1320, the largest display) and four for the iPad (2752 × 2064) in each language, no transparency. They are made and lie in `dist/store/apple/` of the main folder; `store/README.md`
says how `store/pictures.mjs` makes them again.

## What only the owner can do

the developer's Apple account · a Mac or the consent to use the runner · an iPhone or iPad for the test · secrets on GitHub · the last click on *Submit for review*.

## Done when

- `cargo xtask platforms` checks iOS on Linux, and the runner or a Mac builds `TheSpade.app` for simulator and device.
- The simulator plays through step 9 with pictures as proof. The device of step 10 as soon as there is one. What nobody could try is named.
- Texts, pictures and answers are complete in three languages, and `BUILD_AND_PUBLISH.md` in `dist/` is up to date.
