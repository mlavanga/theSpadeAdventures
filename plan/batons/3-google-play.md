# Baton 3: Google Play, and releases on GitHub

**Goal.** The owner can hand the game to the developer whose account publishes it on Google Play: a bundle that Google accepts, and all texts, pictures and answers for the store page. And whoever
visits the public repository finds the `.apk` as a release. The agent uploads nothing to a store and opens no account.

**Decided:** free of charge, package name `thespade.adventures` (on Google Play a new one, see *29 December* below), publication through the existing account of another developer. If that account belongs to a company or was opened before 13 November 2023, the
test with 12 people for 14 days falls away.

**Read first:** `plan/batons/README.md`, `/home/mea/Documents/amazing_game/dist/BUILD_AND_PUBLISH.md` (what the owner was told, with sources), `xtask/src/android.rs`,
`xtask/package/android/AndroidManifest.xml`, `docs/PHONE.md`, `crates/app/src/away.rs`, `crates/app/src/hole.rs`.

## State

**Built in the night to 27 December 2026:** the key (part D), `cargo xtask android --bundle` (part B: it makes the `.apk` and the `.aab` out of the same parts, tested with the real tools), target API 36 in the
manifest with the word about the back key (part A, steps 1 and 2), the texts of the store in three languages, `store/ANSWERS.md` and `store/PRIVACY.md` (part C, without pictures).

**Done in the same night:** the trials on virtual phones with Android 16 and 15 (`docs/PHONE.md`, part 5), what Google would send to a phone (the same files as in the `.apk`), version 0.9.0 as a release on GitHub
(`v0.9.0`), and all pictures of the store in three languages (`store/README.md`; they lie in `dist/store/` of the main folder).

**27 December:** versions 1.0.0 (afternoon) and 1.0.1 (evening) are releases on GitHub, with the packages for Linux and Windows. The `.aab` of 1.0.1 for the store lies in `dist/` of the main folder (`versionCode` 10001).

**27 December: version 1.0.1 was released in the Play Console**, but only for one organisation (see *29 December*). Sent at 22:25; at 22:48 the console called it *Published*, active in 178 countries. The owner had left the Play Console open in Chrome and said "publish the android app via chrome dev tools or playwright cli" (16:05), then agreed to all
declarations, to a key made by Google, and to "public automatically" after the review (21:30). The account belongs to an organisation, so the test with 12 people falls away. Every answer that was given stands in
`store/ANSWERS.md`.

**29 December: nobody else can see it, and nobody ever will.** The public page still gave *not found* after two days. *Test and release → Advanced settings → Managed Google Play* says "Only these organisations can access your app", and the one tick there
cannot be taken away; the console's own data call the app *permanently private*. It was so from the moment it was created. A second entry, made on 29 December in the same way (`thespade.adventures.game`, nothing uploaded), is private too. Google never
makes such an app public, and never gives a package name again: **both names are used up**. The third name, chosen by the owner on 29 December: **`thespade.adventures.app`**.

**The cause:** the login with which both were made is called an admin on the page *Users and permissions*, but Google does not give it the rights of one. The program of the form *Create app* holds the rule: a login with `CAN_CREATE_DASHER_APPS`
(apps for one organisation) and without `CAN_MANAGE_DRAFT_APPS_GLOBAL` gets a private app, and the form then leaves out the questions *App or game* and *Free or paid*. This login has the first right and lacks the second.
`artifacts/full/store/console/rights-now.js` reads its rights again.

**No right turns a private app into a public one.** Google's help: "If you want your app to be publicly available, you will need to publish a new app with a different package name." In the console the lock hangs on a mark of the app
(`permanentlyPrivateApp`), not on the login. So the next steps are:

1. **The rights of an admin have to arrive.** The owner has given them: Google's list of users shows `CAN_MANAGE_PERMISSIONS_GLOBAL` for this login, access granted, no end date. But the console does not apply them, and names no reason. In this order: the owner
   switches *Make this user an account admin* off, saves, switches it on, saves; or the owner creates the app and gives this login the admin right for that one app (rights for single apps do work); or Google's support (*Help* in the console).
   Then open *Create app*, and go on **only if it asks *App or game* and *Free or paid***:
   `TheSpade Adventures`, `thespade.adventures.app`, Italian, game, free. If the two questions are missing, stop: the name would be lost.
2. **Before anything is uploaded** look at *Managed Google Play*: a public app says "Your app is publicly available on Google Play". If it names an organisation instead, stop and ask Google (*Help* in the console).
3. The bundle under the new name: `cargo xtask android --bundle --bundle-name <name>`. It differs from the published one only in its description, its list of resources and its signature. The `.apk` on GitHub keeps `thespade.adventures`, so a phone can have both,
   each with its own saved games.
4. All answers, texts and pictures once more as on 27 December (`store/ANSWERS.md`), send it for review, and **open the public page without an account** before anybody calls it published.
5. Then unpublish the private entry (*Advanced settings → App availability*; "Some apps can be deleted once they're unpublished": deleting needs a yes of the owner), and put the address of the public page into `README.md`.

**How the console was used** (tools in `artifacts/full/store/console`, not in git): the owner ticks *Allow remote debugging for this browser instance* in `chrome://inspect/#remote-debugging`, then `playwright-cli attach
--cdp=remote-debugging://chrome --session=play`, and the owner clicks *Allow*. Only the tab of the console, nothing else. What it taught:

- The check marks of the console say nothing: open every page and look. Not even *Published* and *178 countries* mean that anybody can see the app.
- Pictures for tablets have to be 16:9 there (2560 x 1440), and the store shows pictures in the order in which they were attached, not by name.
- A file of 47 MB takes the tool longer than its 30 seconds. It arrives all the same: look at the page before sending it again.
- New questions since the papers were written: sign-in details, trader status, pictures made with AI (the icon is marked). Google opts every game in to *Google Play Games on PC*; that is switched off, because nobody has tried it.

**Left over:** the steps of 29 December above. The answer about the trader (*yes*, by the owner) went for a review of its own at 22:52. A look at Android 9.

Known since 26 December:

| Google wants | Today |
|---|---|
| `.aab` instead of `.apk` | **Tried by hand, works:** `aapt2 link --proto-format` (build-tools 35, target 36), the library and the assets of today's `.apk`, `bundletool` 1.18.3. `validate` accepts it, `dump config` shows `PAGE_ALIGNMENT_16K`. All files of the trial: `artifacts/full/android/bundle-trial/` (`base/`, `config.json`, `AndroidManifest.xml`, `trial.aab`) |
| A key of our own | done, see part D |
| Target API 36 (compulsory for new apps since 31 August 2026) | in the manifest since 27 December. Before, it was 34 on purpose, because the way back stayed an ordinary key |
| Memory pages of 16 KB | done: the segments of the library are aligned to 0x4000 (`readelf -lW`), `zipalign -P 16` passes |
| 64 bit, no permissions, Vulkan named in the manifest, `appCategory="game"` | done |
| Size | the bundle of the trial has 47 MB. The limit for the base module is 200 or 500 MB, depending on which page of Google one reads |

## Steps

### A. Android 16 as target

1. Raise `targetSdkVersion` to 36. Read what changes: <https://developer.android.com/about/versions/16/behavior-changes-16> and the page for 15.
2. **Back key:** with 36 the system no longer sends `KEYCODE_BACK`. `android:enableOnBackInvokedCallback="false"` on the application is the official way out for now. The game needs the key
   (`crates/app/src/away.rs`: it closes a page or opens the pause).
3. **Edges:** from 35 on the picture always reaches below the bars of the system, and nothing can switch that off with 36. Our window already goes around the hole of the camera (`hole.rs`); try the bars at the top and
   at the bottom, with gestures and with three buttons.
4. **Large screens:** from 600 dp on the system ignores `screenOrientation`, but not for games (`appCategory="game"`, which we have). Try it on a tablet size all the same.
5. The virtual phone here has Android 15 (`system-images/android-35`). For this item it needs Android 16: `sdkmanager "system-images;android-36;google_apis;x86_64"` (about 1.5 GB, a tool of Google, allowed). One emulator at a time.

### B. The bundle

`BUNDLETOOL=artifacts/full/android/bundletool/bundletool-all-1.18.3.jar cargo xtask android --bundle` → `dist/TheSpade-android.aab`, signed if `THESPADE_KEY` and `THESPADE_KEY_PASSWORD_FILE` name the key, otherwise without a signature. A bundle is a zip:

```text
BundleConfig.pb                       written by bundletool
base/manifest/AndroidManifest.xml     from aapt2 --proto-format
base/resources.pb, base/res/…         from aapt2 --proto-format
base/lib/arm64-v8a/libthespade_android.so
base/assets/…                         our assets
```

1. Google's `bundletool` makes it from a `base.zip` with the same folders without `base/`: `java -jar bundletool.jar build-bundle --modules=base.zip --output=…aab --config=BundleConfig.json`. In the
   config: uncompressed libraries with an alignment of 16 KB, and no division by language (`LANGUAGE`, `negate`), or a phone gets only its own texts. Assets may be compressed: the engine reads them through the
   system. Java 25 is installed. The tool lies in `artifacts/full/android/bundletool/bundletool-all-1.18.3.jar` (from the GitHub releases of `google/bundletool`, sha256 `a099cfa1543f…`), never in git. `xtask` looks for it in
   `BUNDLETOOL` or in the SDK folder and says how to get it. Making the bundle takes half a minute.
2. **Signing:** `jarsigner` with the key of the owner. Path from `--key` or `THESPADE_KEY`, the password is asked for or comes from an environment variable. Never on the command line, never in a log or a file. Without
   a key the bundle is made unsigned, with one line that says so. For trials make a throw-away key in the scratch folder. The real one: part D.
3. **Try what Google would send to a phone:** `bundletool build-apks --connected-device` or `--mode=universal`, install that on the virtual phone, run `artifacts/full/app/try.sh` with it.
4. **Version:** `versionCode` comes from the version in `Cargo.toml` (`code()` in `android.rs`): 0.1.0 is 100. Every upload needs a higher one, so the first one for the store should be 1.0.0 → 10000.
5. The `.apk` stays as it is, for passing the game on by hand. Rust tests for the new commands, as the module has them already.

### C. The store page (after baton 2)

Folder `store/google/{it-IT,en-GB or en-US,es-ES}/` in git, texts as plain files, pictures in `dist/store/` (not in git):

- Name (30 characters), short text (80), long text (4 000), what is new (500). Count the characters by a script. No claims that nobody can prove ("best"), no names of other games or films.
- Icon 512 × 512 (32-bit PNG) from `xtask/package/android/res/drawable/emblem.xml`, banner 1024 × 500 without transparency, **at least 3, better 8 pictures of 1920 × 1080** from the game on the size of a phone, 4 of the size of a tablet.
  Take them from the real game with test hooks, without a pointer, without hints, in each language.
- `store/google/ANSWERS.md`: every form with the answer to click. Data safety: nothing is collected or shared. Advertising: none. Purchases: none. Access: no login. Age rating: fights against fantasy
  creatures, no blood (look whether that is true), nothing else. Audience: 13 and older, because an audience of children brings many more rules.
- `store/PRIVACY.md` in three languages: the game collects nothing and sends nothing; the saved game stays on the device and goes away with the app. The owner puts it on a public page and fills in the address and a contact e-mail.
  Do not write any address of the owner into it.

### D. The key, and the release on GitHub

1. **Two keys since 27 December.** A phone replaces an app only by one with the same signature. The owner has decided that Google makes a key of its own, so nobody can change from the `.apk` of GitHub to the app of Google Play
   without removing the first one and losing its saved game. Our key signs the `.apk` and what is uploaded to Google. From 2027 on Google also wants the key of apps outside the store registered by a developer whose identity is checked: that is then the same developer, who has to register our key as well.
   - It exists since 27 December 2026: `/home/mea/Documents/amazing_game/artifacts/keys/` (`thespade.jks`, `password.txt`, `LEGGIMI.txt`), 4 096 bits, valid until 2054, readable only by the owner
     (`700`, `600`), ignored by git. SHA-256 of the certificate: `C6:5A:4A:7E:41:5F:B4:9E:64:97:67:2C:25:C1:F8:4C:92:8A:43:C0:80:28:7E:58:63:A1:A4:11:67:70:C8:38`. Never in git, never in a
     log, never tidied up. The owner needs a copy of the folder somewhere else.
2. **`cargo xtask android`** takes the key from `THESPADE_KEY` and `THESPADE_KEY_PASSWORD_FILE` and falls back to the test key with one line that says so.
3. **Release:** `gh release create v<version> --target main --title … --notes-file … dist/TheSpade-android.apk`. No `--prerelease`: `README.md` links to `releases/latest`, which leads past those. Only an `.apk` that was built from the pushed commit, signed with the real key, and
   has passed `try.sh` on two sizes and the trial by touch. The notes (English, with a short Italian part) say what the game is, what a device needs (Android 9, 64 bit, Vulkan), how to install it, that an app with the
   test key has to be removed first, and the sha256 of the file. Packages for Linux and Windows can go along if they come from the same commit.
4. `README.md` gets a link to the release at *Just play*. Then load the file from GitHub once, without signing in, and compare the sha256.

## Done when

- The release is on GitHub, the file loads without signing in, installs on a fresh virtual phone, starts and plays.

- `cargo xtask android --bundle` makes a file that `bundletool validate` accepts, and the apps made from it run on a virtual phone with Android 16: start, touch, home key, back key, saving, *Continua*, phone and tablet size.
- The old `.apk` still works on Android 15, and on Android 9 as far as the emulator allows it.
- Texts, pictures and answers are complete in three languages.
- `BUILD_AND_PUBLISH.md` in `dist/`, section 4.1, says what is ready now, and `docs/STATUS.md` as well.
- The owner has a list of what only they and the developer can do: account, key, web page with the privacy policy, clicks.
