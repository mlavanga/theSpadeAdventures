# Baton 4: iPhone and iPad, the App Store

**Goal.** The same game as an app for iPhone and iPad, tried in the simulator and on a real device, ready to be uploaded by the owner. No Objective-C and no Swift: the program is Rust.

**Read first:** `plan/batons/README.md`, `/home/mea/Documents/amazing_game/dist/BUILD_AND_PUBLISH.md` section 5, `bins/thespade-android`, `crates/app/src/{android,system,away,hole,native}.rs`,
`docs/design/touch-and-android.md`, `xtask/src/platforms.rs`. Baton 3 is the model for everything around the store.

## State

Not begun. Known since 26 December:

- winit 0.30.13 (window, touch: UIKit), wgpu 30 (Metal) and cpal 0.17 (Core Audio) support iOS out of Rust. In Bevy 0.20 the attribute `bevy_main` does nothing on iOS: the program is an
  ordinary executable with `fn main()`, and winit calls `UIApplicationMain` by itself. So no `main.m` is needed.
- **Compile test from Linux:** `SDKROOT=<any empty folder> CC_aarch64_apple_ios=true AR_aarch64_apple_ios=true CARGO_TARGET_DIR=$PWD/target/cross cargo check -p thespade --target aarch64-apple-ios`.
  It checks all Rust code. Without the stand-ins the C parts ask for `xcrun`, which only a Mac has. **On 26 December the whole game passed this test without a single change** (11 minutes,
  `artifacts/full/ios/check-2.txt`).
- Linking, the simulator, signing and uploading need a **Mac**: Xcode exists for nothing else. The repository is public, so **GitHub's Macs cost nothing** and have no limit of minutes
  (read in GitHub's documentation on 26 December). Label **`macos-26`**: 3 cores (M1), **7 GB of memory, 14 GB of disk**, up to 6 hours for a job, Rust 1.100.1 and rustup installed, Xcode **26.6** as default, simulators
  with iOS 26.2, 26.4 and 26.5 (iPhone 17, iPad Pro 13" M5 and others). Labels with `-large` or `-xlarge` cost money: never use them. `xcode-27` is an image of its own: not for us before winit knows UIScene.
- Publication goes through the account of a developer who already has one with Apple. An iPhone or a Mac of the owner: not known yet.
- **An iPhone at this Linux laptop:** `ideviceinstaller install TheSpade.ipa` and `idevicesyslog` (Fedora: `ideviceinstaller`, `libimobiledevice-utils`; `usbmuxd` is installed) do what `adb install` and `adb logcat` do. The app has to be
  signed with a certificate of the developer, and the iPhone has to be registered in their account. TestFlight needs neither cable nor registration.

### The trap with the largest consequences: Xcode 26 or 27

Apps built with the iOS **27** SDK do not start at all unless they use the *UIScene life cycle*. **winit 0.30.13 does not know it** (no word of it in its sources), so Bevy 0.20.1 does not either.

- Until April 2027 Apple accepts apps made with Xcode **26**. With it the game starts as it is. So: **build with Xcode 26.x** and upload before April 2027.
- After that Xcode 27 is compulsory. Then winit needs the change from <https://github.com/rust-windowing/winit/pull/4723> (backports to 0.30.x exist as pull requests of forks) or a Bevy with a newer winit. Look first at what winit has
  released by then. A patch of a foreign library is a decision for an ADR: `[patch.crates-io]` compiles the engine again for everybody, so put it only into the build for iOS.

## Steps

### A. On this laptop

1. **`bins/thespade-ios`**: like `thespade-android` an almost empty crate, but with `fn main()`, `#![cfg(target_os = "ios")]`, the same `parts.rs` and `AsleepPlugin`. Add it to the list of `xtask platforms` with the stand-ins above,
   so that it keeps compiling.
2. Every place that asks for Android today (`grep -rn 'target_os = "android"' crates`): `IS_FOR_FINGERS` in `crates/input/src/engine.rs`, `pace.rs`, `screen.rs` (no full-screen option), `data_folder` in `ts_net`. For the saved game
   `crates/save/src/folder.rs` needs a line for `ios`: `$HOME/Library/Application Support` (HOME is the folder of the app there).
3. **`crates/app/src/ios.rs`**: `graphics()` with the same modest limits as on Android (they saved the game on the Galaxy); `window()` with `prefers_status_bar_hidden`, `prefers_home_indicator_hidden` and
   `preferred_screen_edges_deferring_system_gestures` (all three exist in Bevy's `Window`); a message if the game fails, inside the window; assets from the folder of the program (`TheSpade.app/assets`, which the
   engine finds by itself).
4. **Safe area:** `hole.rs` moves everything away from the hole of the camera. On iOS the numbers come from `safeAreaInsets` (crate `objc2-ui-kit`, already in `Cargo.lock`). In landscape both sides have one.
5. **Pause:** calls and the way to the home screen arrive as `AppLifecycle` messages, as on Android (`away.rs`). Sound after a call: `Device` in `crates/audio/src/native.rs` opens the device again after two silent seconds; try it.
6. **Package** in `xtask/package/ios/`: `Info.plist` (landscape only, `UIRequiresFullScreen`, `UILaunchScreen`, category *role-playing games*, `ITSAppUsesNonExemptEncryption` = false, `CFBundleLocalizations` it, en, es, oldest iOS that Bevy and Metal
   allow, at least 13; `CADisableMinimumFrameDurationOnPhone` if 120 pictures a second are wanted), icon 1024 × 1024, `PrivacyInfo.xcprivacy` (nothing collected; reasons for *file timestamp* and *system boot time*, which the Rust standard library uses), a
   small Xcode project without any code of its own.
7. **`cargo xtask ios [--simulator]`**: cargo build, then `TheSpade.app`. On anything but a Mac it says in one line what is missing, as `xtask android` does.
8. **`.github/workflows/ios.yml`**: started only by hand (`workflow_dispatch`), `runs-on: macos-26`, time limit 120 minutes, cargo's downloads and build folder in the cache of GitHub, no debug information (the disk is small), first job: build for the simulator, start, take pictures, 30 s of play by test hooks; second job: archive, sign, upload to TestFlight. The keys
   are *secrets* that the owner enters on GitHub, never in git. **Do not start it before the owner has said yes** (asked on 26 December, 23:43; look for the answer in `docs/STATUS.md`). The second job sends the app to Apple and
   needs a yes of its own.

### B. With a Mac or the runner

9. Simulator: iPhone (large) and iPad 13": start, title, new game, one minute of play by touch, home, back, *Continua*. Pictures for the store come from here.
10. A real device through TestFlight: pictures a second, heat, sound with the switch for silence, a call, the hole of the camera on both sides.
11. Repairs. Plan for one or two rounds.

### C. The store page (after baton 2)

`store/apple/{it,en,es}/`: name (30), subtitle (30), description (4 000), keywords (100), what is new; pictures: iPhone 2622 × 1206 or 2556 × 1179, iPad 2752 × 2064, no transparency; answers for age rating, privacy
(*no data collected*), encryption (none), trader in the EU (the owner decides), notes for the reviewer (no login, how to start a fight). Privacy text: `store/PRIVACY.md` of baton 3.

## What only the owner can do

the developer's Apple account · a Mac or the consent to use the runner · an iPhone or iPad for the test · secrets on GitHub · the last click on *Submit for review*.

## Done when

- `cargo xtask platforms` checks iOS on Linux, and the runner or a Mac builds `TheSpade.app` for simulator and device.
- The simulator plays through step 9 with pictures as proof. The device of step 10 as soon as there is one. What nobody could try is named.
- Texts, pictures and answers are complete in three languages, and `BUILD_AND_PUBLISH.md` in `dist/` is up to date.
