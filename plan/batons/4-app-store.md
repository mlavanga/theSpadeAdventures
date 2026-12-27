# Baton 4: iPhone and iPad, the App Store

**Goal.** The same game as an app for iPhone and iPad, tried in the simulator and on a real device, ready to be uploaded by the owner. No Objective-C and no Swift: the program is Rust.

**Read first:** `plan/batons/README.md`, `/home/mea/Documents/amazing_game/dist/BUILD_AND_PUBLISH.md` section 5, `bins/thespade-android`, `crates/app/src/{android,system,away,hole,native}.rs`,
`docs/design/touch-and-android.md`, `xtask/src/platforms.rs`. Baton 3 is the model for everything around the store.

## State

**27 December: the app exists, and it plays in the simulator.** Everything that can be done on Linux is done (part A below) and joined with the three languages. The owner said yes to GitHub's Macs at 16:05, as long as they are
free. Run [52127578840](https://github.com/mlavanga/theSpadeAdventures/actions/runs/52127578840), from commit `d17017b`:

| Job | Result |
|---|---|
| *Played in the simulator* | **passed at the first attempt on a Mac**, 71 minutes: the app made in 19, an iPhone 17 Pro in 34, an iPad Pro 13" in 16, both with iOS 26.5. Sixteen steps by touch on each: title, menu, new game, hero, view, running, a tap far ahead, second weapon, rolling, climbing, swinging, map, options, home key, saving, *Continua* at the same place. Nothing was reported as a fault. The pictures were looked at: sharp, nothing under the camera or the round corners |
| *Packed for devices* | **passed at 18:42**, 22 minutes on a Mac, after two hours of waiting for a free one: `TheSpade-ios-unsigned.ipa`, 46 MB, version 1.0.0, Xcode 26.6, iOS 16 or newer, iPhone and iPad, three languages. It lies in `dist/` of the main folder. The same program with the names of its functions, for reports of crashes: `artifacts/full/github/ios/devices/names`, and for 90 days at the run |

The other steps of `e2e/touch/steps.mjs` (talk, fights, flask, sheet, journey, defeat) have run on Android only: leave the field *steps* empty to play all of them, which takes much longer. Speed, sound and heat say nothing in a
simulator: it draws on a virtual chip.

GitHub often has no free Mac. Then a job ends after 15 minutes without having begun ("The job was not acquired by Runner of type hosted"). `artifacts/full/ios/github/again.py <run>` waits for a run and asks again until there is one.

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
| Description of the app, icon, start picture, privacy | `xtask/package/ios`; `tools/icons.py` draws the pictures again |
| Building and packing, `cargo xtask ios [--simulator] [--fast] [--number N]` | `xtask/src/ios.rs` |
| Playing by touch in the simulator, `node e2e/touch/play.mjs --app dist/ios-simulator/TheSpade.app` | `e2e/touch/simulator.mjs` |
| Signing it for the store and sending it there, `cargo xtask ios-sign` | `xtask/src/ios_sign.rs` |
| All of it on GitHub, started by hand | `.github/workflows/ios.yml` |

Decided, with the reasons in the comments there:

- **Oldest system: iOS 16.** iPadOS 15 still runs on iPads whose chip cannot compare depths, and the engine does that for every shadow.
- **No key and no button ends the game**, as Apple wants it: the menu has no *Esci*. If the game cannot draw any more, a message of the system says so and stays.
- **Sound:** the category that the system gives by itself (`SoloAmbient`): the switch for silence counts, and music of another app stops.
- **Both sides of a phone stay free** for the camera and the round corners. The line at the lower edge is thinner than the edge that the display leaves free anyway.
- **The first swipe over an edge belongs to the game**, only the second one to the system.
- **The privacy file** gives three reasons for functions that could recognise a device. Their numbers are from memory: compare them with Apple's list before the first upload.

### The first run on GitHub

1. GitHub offers *Run workflow* only for a file on the branch `main`.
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

**Decided by the owner on 27 December 2026: the keys come to GitHub as secrets,** entered by the owner and the developer. Never ask for them, never look at them.

`cargo xtask ios-sign` signs the app for the store (`dist/TheSpade-ios.ipa`), and with `--send` it hands it to Apple. It runs on a Mac of the developer or, as the last job of
`.github/workflows/ios.yml`, on GitHub's. **Neither has been tried:** nobody has given a key yet. It sends the game to Apple in the name of the developer, so it needs their consent and the owner's yes.

**The developer makes these once,** on <https://developer.apple.com/account> and <https://appstoreconnect.apple.com>:

| What | Where | Name of the secret |
|---|---|---|
| The identifier `thespade.adventures`, without extra abilities | *Identifiers* | |
| The app, with this identifier | App Store Connect, *Apps*, **+** | |
| A certificate *Apple Distribution*, exported with its private key as a `.p12` file with a password | *Certificates*, then the keychain of their Mac: *Export* | `IOS_CERTIFICATE` (the file as base64), `IOS_CERTIFICATE_PASSWORD` |
| A profile of the kind *App Store Connect* for the identifier and this certificate, a `.mobileprovision` file | *Profiles* | `IOS_PROFILE` (the file as base64) |
| A key for App Store Connect with the role *Developer* or *App Manager*. The file can be loaded only once | App Store Connect, *Users and Access*, *Integrations*, *App Store Connect API* | `APPLE_KEY` (the text of the `.p8` file), `APPLE_KEY_ID`, `APPLE_ISSUER_ID` |

**On GitHub:** *Settings → Environments → New environment*, name `store`. Under *Required reviewers* the developer or the owner, so that somebody is asked before the keys are used. Under *Deployment branches* only
`main`. The six secrets of the table under *Environment secrets*. `base64 -i file | pbcopy` puts a file into the clipboard of a Mac, `base64 -w0 file` prints it on Linux. Visitors cannot read secrets, and no pull request
of a stranger gets them, but whoever may write to the repository can use them. The key opens all apps of the developer, not only this one: they have to know that.
Narrower would be an *individual key* of a user whom the developer lets see this app alone (role *Developer*); whether `altool` takes one has to be tried.

Then *Run workflow* with a tick at *Sign the app and send it to App Store Connect*. The job waits until the app has been played in the simulator and packed for devices.

**The certificate without a Mac,** on any Linux computer (tried with throw-away keys up to the finished `.p12`; whether a Mac takes it, the first run shows):

```bash
mkdir -m 700 ~/apple-keys
openssl req -new -newkey rsa:2048 -nodes -keyout ~/apple-keys/apple.key -out ~/apple-keys/apple.csr -subj "/CN=TheSpade Adventures/C=IT"
# Certificates, +, Apple Distribution: hand in apple.csr, put distribution.cer into the same folder
openssl x509 -inform DER -in ~/apple-keys/distribution.cer -out ~/apple-keys/distribution.pem
openssl pkcs12 -export -legacy -inkey ~/apple-keys/apple.key -in ~/apple-keys/distribution.pem -out ~/apple-keys/apple.p12   # asks for a new password
```

`-legacy`, because a Mac does not read what OpenSSL 3 writes otherwise.

**On a Mac of the developer** the certificate already lies in the keychain and nothing has to be uploaded anywhere. The key goes to `~/.appstoreconnect/private_keys/AuthKey_<id>.p8`, the unsigned app from the run or from `cargo xtask ios` to `dist/`:

```bash
APPLE_KEY_ID=… APPLE_ISSUER_ID=… cargo xtask ios-sign --profile TheSpade.mobileprovision --send
```

Without `--send` nothing leaves the Mac; Apple's app *Transporter* (Mac App Store) can send the file as well. After some minutes the build appears in App Store Connect under *TestFlight*, and testers of the team get it at once.

- **To check at the first run:** the job *Played in the simulator* prints `xcrun altool --help`. Apple calls `--upload-app`, which the command uses, older than `--upload-package`. If it is gone, `send` in `xtask/src/ios_sign.rs` is the place.
- Every upload needs a higher number than the one before: the workflow takes the number of its run, by hand it is `cargo xtask ios --number`.
- For a device on a cable: a certificate *Apple Development*, a profile *iOS App Development* that lists the device, and `get-task-allow` true. The command refuses such a profile, because the store does.

### B. With a Mac or the runner

9. Simulator: iPhone and iPad: start, title, new game, one minute of play by touch, home, back, *Continua*. The workflow does this. Pictures for the store come from here: `NN-step.png` has the size of the screen.
10. A real device through TestFlight: pictures a second, heat, sound with the switch for silence, a call, the hole of the camera on both sides.
11. Repairs. Plan for one or two rounds.

### C. The store page

Written: `store/apple/{it,en-US,es-ES}/` holds name (30), subtitle (30), description (4 000), keywords (100) and what is new, and `python3 -I store/check.py` counts the letters. `store/ANSWERS.md` has the answers for
age rating, privacy (*no data collected*), encryption (none) and the notes for the reviewer; trader in the EU: yes, the owner publishes the game as part of a business (27 December). The page about privacy is `store/PRIVACY.md`.

Pictures: six for the iPhone (2868 × 1320, the largest display) and four for the iPad (2752 × 2064) in each language, no transparency. They are made and lie in `dist/store/apple/` of the main folder; `store/README.md`
says how `store/pictures.mjs` makes them again.

## What only the owner can do

the developer's Apple account · a Mac or the consent to use the runner · an iPhone or iPad for the test · secrets on GitHub · the last click on *Submit for review*.

## Done when

- `cargo xtask platforms` checks iOS on Linux, and the runner or a Mac builds `TheSpade.app` for simulator and device.
- The simulator plays through step 9 with pictures as proof. The device of step 10 as soon as there is one. What nobody could try is named.
- Texts, pictures and answers are complete in three languages, and `BUILD_AND_PUBLISH.md` in `dist/` is up to date.
