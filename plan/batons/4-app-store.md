# Baton 4: iPhone, iPad and Mac, the App Store

**Goal.** The same game as an app for iPhone and iPad, tried in the simulator and on a real device, ready to be uploaded by the owner. No Objective-C and no Swift: the program is Rust.

**Read first:** `plan/batons/README.md`, `/home/mea/Documents/amazing_game/dist/BUILD_AND_PUBLISH.md` section 5, `bins/thespade-android`, `crates/app/src/{android,system,away,hole,native}.rs`,
`docs/design/touch-and-android.md`, `xtask/src/platforms.rs`. Baton 3 is the model for everything around the store.

## State

**30 December, 11:25: the app for iPhone and iPad is with Apple again, "Waiting for Review".** The first answer came at 5:16, seven hours after sending: *Guideline 2.1, Information Needed, New App Submission*. It names no fault. Apple asks this
of new apps, so expect it for the Mac as well:

- **Seven answers**, as a reply and in the notes for the reviewer. They are in `store/apple/review.txt` and `review-mac.txt`; the second one is already in the page of the Mac version.
- **A recording of the screen of a real device with the newest system, which begins with the start of the app and shows how one plays.** A simulator does not count, and nobody passes one off as a device. What Apple has is 34 seconds
  from a tester's iPhone 16 Pro Max. Its weak points, all but the last one told to Apple: iOS 27.2.1 while 27.3.1 was the newest, the game had been running before, so there is no title and no choice of a hero, and there is neither a vine nor a fight
  in it. **If Apple asks again**, record anew: update the device, close the game, start the recording, then title, *New Game*, hero, *Easy*, a vine ladder, a vine, a fight, the map. Send the file as a document, because messengers shrink videos
  (this one arrived with 288 × 640 pixels). It must not show anybody's messages.
- After changes: *Update Review* on the page of the version, and only then does *Resubmit to App Review* wake up in the submission.
- **The page of a version has a new first tab, *Header and Search Results***, which was empty and made the whole page look as if it had no pictures. Header, search picture and the medium iPhone are filled now in all three languages
  (`store/README.md`). Look at the corners of such a picture in full size: the first one had a scrap of the display in it.

**29 December, 22:17: the app for iPhone and iPad was with Apple for the first time.** After the approval it becomes public by itself, free of charge, in 174 countries. Then it stands at <https://apps.apple.com/app/id6853794463>; until that page
opens for everybody, nobody calls it published. It is version 1.0.1. The holder of the developer account had signed our app and uploaded it with a key of their own on the same evening; the owner's login filled in the rest in App Store Connect.

What that evening taught:

- **Whoever fills in the entry with a key does not get to the end.** A key cannot answer *App Privacy*, and there are three new questions about the age. Without them there is no *Add for Review*, and the page does not say why. In the browser both take a minute (`store/ANSWERS.md`).
- **The rights of a login.** *Admin* in App Store Connect is not enough to make certificates: with the account of a company that takes the tick *Access to Certificates, Identifiers & Profiles* in *Users and Access*. A key for the whole team can only be made by
  the holder or an admin after the holder has asked for access once.
- **Swords are weapons** for the age rating.
- **Pictures of the first language stand in for all others.** The page then shows them there as well and counts "0 of 10": every language wants its own upload, and only that number tells whether it has had it.

**The Mac App Store is prepared, and nothing has been sent.** The page of the version for macOS (1.0.2) is filled in: texts and eight pictures in each language, contact, release by itself. The app passed its trial in the sandbox on 29 December
(run [52621620659](https://github.com/mlavanga/theSpadeAdventures/actions/runs/52621620659): it plays, saves, closes, and asks for no permission). **Only the signature is missing.** The owner's login is *Admin*, and App Store Connect shows the tick for
certificates; developer.apple.com still answers "You currently don't have access to this membership resource. Contact your team's Account Holder" (last asked on 30 December, 11:25, also after a new sign-in). So either the holder takes the right away and gives
it again, or whoever signed the app for iPhone signs this one: *On a Mac of the developer*, [below](#the-mac-app-store).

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
| Signing it for the store and sending it there, `cargo xtask ios-sign` | `xtask/src/ios_sign.rs`, and what it shares with the Mac: `apple.rs` |
| The app for the Mac App Store, `cargo xtask mac-store` | `xtask/src/mac_store.rs`, `.github/workflows/mac-store.yml` |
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

- `altool` of Xcode 26.6 (read on 29 December): `--upload-package <file> --api-key <id> --api-issuer <id>`, the same for both apps (`Key::send` in `xtask/src/apple.rs`).
- Every upload needs a higher number than the one before: the workflow takes the number of its run, by hand it is `cargo xtask ios --number`.
- For a device on a cable: a certificate *Apple Development*, a profile *iOS App Development* that lists the device, and `get-task-allow` true. The command refuses such a profile, because the store does.

### The Mac App Store

`cargo xtask mac-store` turns the finished package for macOS (`dist/TheSpade-macos/`) into the app for the store: the same program that somebody has tried, without the server and the website, with the licences inside. It has to live in Apple's
sandbox: there it sees only its own folder. Without a profile the command signs in nobody's name, so that the app can be tried on that Mac; with one it makes `dist/TheSpade-macos.pkg`, and `--send` hands that to Apple.

`gh workflow run mac-store.yml --ref main -f run=<a run of ci.yml>` does it on a Mac of GitHub and plays a little in the sandbox (without `run` it makes the package itself, half an hour longer, but only one wait for a free Mac); `-f send=true` signs and sends as well.

**On a Mac of the developer** nobody needs Rust or this repository: the run keeps *TheSpade-macos-store-unsigned* with the app and `sign.sh`. With both certificates in the keychain, `bash sign.sh TheSpade.provisionprofile` makes the signed
`TheSpade-macos.pkg` out of it, and Apple's app *Transporter* sends that. A test holds the script to the same calls as the command.

| What the store wants | Where it is |
|---|---|
| No names of functions that macOS keeps for itself. The library for the window (`winit` 0.30.13) names two, for blurred windows, and in December 2026 Apple sent back other programs for them ([one](https://github.com/Zanttux/text3/issues/849), [another](https://github.com/alexiusacademia/tessel/issues/20)) | the game brings both names itself (`bins/thespade/src/blur.rs`), and `cargo xtask dist` refuses a program that still asks the system for one (`xtask/src/macos.rs`) |
| The oldest system: 14.2, because the library for the sound names a function of that version. For an app without an Intel part Apple wants 12 or newer | `OLDEST` in `xtask/src/macos.rs`, `xtask/package/Info.plist` |
| The sandbox, and nothing in it that the game does not need. It needs nothing: no internet, no files of the player, and no USB or Bluetooth, because it reads no game controllers | `rights_of` in `xtask/src/mac_store.rs` |
| Two certificates instead of one: *Apple Distribution* for the app, *Mac Installer Distribution* for the package around it. A profile *Mac App Store Connect* for `thespade.adventures` | secrets of the environment `store`: `IOS_CERTIFICATE` and `IOS_CERTIFICATE_PASSWORD` (the first one is the same as for iPhone and iPad), `MAC_CERTIFICATE`, `MAC_CERTIFICATE_PASSWORD`, `MAC_PROFILE`; besides `APPLE_KEY`, `APPLE_KEY_ID` and `APPLE_ISSUER_ID` |
| No file with the mark of the internet (`com.apple.quarantine`). A profile that a browser has loaded carries it, its copy in the app as well, and Apple [sends the package back](https://developer.apple.com/forums/thread/770778) (ITMS-91109) | cleared before the signature: `unmark` in `xtask/src/mac_store.rs` |
| Pictures of 2880 × 1800 in each language | `store/pictures.mjs`, device `mac` |

A certificate *Mac Installer Distribution* without a Mac: the same three commands as above, with the other kind at *Certificates*.

### B. With a Mac or the runner

9. Simulator: iPhone and iPad: start, title, new game, one minute of play by touch, home, back, *Continua*. The workflow does this. Pictures for the store come from here: `NN-step.png` has the size of the screen.
10. A real device through TestFlight: pictures a second, heat, sound with the switch for silence, a call, the hole of the camera on both sides.
11. Repairs. Plan for one or two rounds.

### C. The store page

Written: `store/apple/{it,en-US,es-ES}/` holds name (30), subtitle (30), description (4 000), keywords (100) and what is new, and `python3 -I store/check.py` counts the letters. `store/ANSWERS.md` has the answers for
age rating, privacy (*no data collected*), encryption (none) and the notes for the reviewer; trader in the EU: yes, the owner publishes the game as part of a business (27 December). **All of it stands in App Store Connect since 29 December.** The page about privacy is `store/PRIVACY.md`.

Pictures: six for the iPhone (2868 × 1320, the largest display) and four for the iPad (2752 × 2064) in each language, no transparency. They are made and lie in `dist/store/apple/` of the main folder; `store/README.md`
says how `store/pictures.mjs` makes them again.

## What only the owner can do

the developer's Apple account · a Mac or the consent to use the runner · an iPhone or iPad for the test · secrets on GitHub · the last click on *Submit for review*.

## Done when

- `cargo xtask platforms` checks iOS on Linux, and the runner or a Mac builds `TheSpade.app` for simulator and device.
- The simulator plays through step 9 with pictures as proof. The device of step 10 as soon as there is one. What nobody could try is named.
- Texts, pictures and answers are complete in three languages, and `BUILD_AND_PUBLISH.md` in `dist/` is up to date.
