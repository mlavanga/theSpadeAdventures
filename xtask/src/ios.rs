//! The app for iPhone and iPad: `dist/TheSpade-ios-unsigned.ipa`, which a developer registered with Apple has to sign, or with `--simulator` the
//! one for the virtual devices of a Mac. Only a Mac with Xcode can make it, because the libraries of iOS are nowhere else. There is no Xcode
//! project: an app is a folder, and what a project would do with it are the few calls below.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::{anonymous, files, licences, native, proc, site};

/// What the app is made for: the names that Rust, Xcode and the description of the app have for it.
pub struct Kind {
    pub triple: &'static str,
    sdk: &'static str,
    platform: &'static str,
}
pub const DEVICE: Kind = Kind {
    triple: "aarch64-apple-ios",
    sdk: "iphoneos",
    platform: "iPhoneOS",
};
const SIMULATOR: Kind = Kind {
    triple: "aarch64-apple-ios-sim",
    sdk: "iphonesimulator",
    platform: "iPhoneSimulator",
};

pub const PACKAGE: &str = "thespade-ios";
/// The description of the app calls the program so.
const PROGRAM: &str = "TheSpade";
pub const APP: &str = "TheSpade.app";
pub const IPA: &str = "TheSpade-ios-unsigned.ipa";
/// The first system that runs only on chips which can compare depths (A9 and newer), as the engine does for every shadow. iPadOS 15 still runs on
/// an iPad Air 2, which cannot.
const OLDEST: &str = "16.0";
/// Apps made with the Xcode after this one do not start unless their window belongs to a scene, and the library that opens the window (`winit`
/// 0.30) knows none.
const NEWEST_XCODE: u32 = 26;

/// The description of the app, and what it says about the player.
const INFO: &str = include_str!("../package/ios/Info.plist");
const PRIVACY: &str = include_str!("../package/ios/PrivacyInfo.xcprivacy");

/// Functions of the system for which Apple wants a reason, by the name that it has for them. The store refuses an app that uses one and does not
/// say so in `PrivacyInfo.xcprivacy`.
const REASONS: [(&str, &[&str]); 4] = [
    (
        "FileTimestamp",
        &[
            "_stat",
            "_fstat",
            "_fstatat",
            "_lstat",
            "_getattrlist",
            "_fgetattrlist",
            "_getattrlistat",
            "_getattrlistbulk",
        ],
    ),
    ("SystemBootTime", &["_mach_absolute_time"]),
    ("DiskSpace", &["_statfs", "_fstatfs", "_statvfs", "_fstatvfs"]),
    ("UserDefaults", &["_OBJC_CLASS_$_NSUserDefaults"]),
];

#[derive(clap::Args)]
pub struct Args {
    /// The app for the simulator of this Mac, for a script: it obeys commands (crates/app/src/hooks.rs).
    /// Becomes dist/ios-simulator/TheSpade.app
    #[arg(long)]
    simulator: bool,
    /// Without the optimisation of the game as a whole, which takes long and much memory: for trials, because the game runs slower.
    /// For the simulator it is always so
    #[arg(long)]
    fast: bool,
    /// The number of this upload. Apple takes each only once for a version, and only a higher one than before. Without it: the version
    #[arg(long)]
    number: Option<u32>,
    /// Folder for the build, which takes about 6 GB
    #[arg(long, default_value = native::CROSS)]
    build: PathBuf,
    /// Compile so many things at once. Without it: as cargo likes
    #[arg(long, short)]
    jobs: Option<u32>,
}

impl Args {
    fn kind(&self) -> &'static Kind {
        if self.simulator { &SIMULATOR } else { &DEVICE }
    }

    /// `web` has no optimisation of the game as a whole.
    fn profile(&self) -> &'static str {
        if self.fast || self.simulator { "web" } else { "release" }
    }

    /// The cargo call that builds the program. Rust asks Xcode by itself for the libraries, and for the compiler that SQLite needs.
    fn cargo(&self) -> Command {
        let mut cargo = proc::cargo();
        cargo.args(["build", "--profile", self.profile()]);
        cargo.args(["--package", PACKAGE, "--target", self.kind().triple]);
        cargo.env("CARGO_TARGET_DIR", &self.build);
        cargo.env("IPHONEOS_DEPLOYMENT_TARGET", OLDEST);
        if self.simulator {
            cargo.args(["--features", "testhooks"]);
        }
        if let Some(jobs) = self.jobs {
            cargo.args(["--jobs", &jobs.to_string()]);
        }
        cargo
    }
}

pub fn run(args: &Args) -> Result<()> {
    let kind = args.kind();
    // Whoever asks before the build does not wait half an hour for the answer.
    let xcode = Xcode::find(kind)?;
    native::require_installed(&[kind.triple])?;
    let end = match args.profile() {
        "release" => ". At the end the game is optimised as a whole: for minutes nothing seems to happen",
        _ => "",
    };
    println!("{PACKAGE} for {}{end}", kind.triple);
    proc::run(&mut args.cargo())?;

    let root = proc::root();
    let dist = root.join("dist");
    let built = root.join(&args.build).join(kind.triple);
    // An app for a device travels in an archive with this folder in it. The simulator takes it as it is.
    let around = if args.simulator {
        dist.join("ios-simulator")
    } else {
        built.join("app").join("Payload")
    };
    let app = around.join(APP);
    let program = built.join(args.profile()).join(PACKAGE);
    files::create_folder(&dist)?;
    fill(&root, &program, &info(kind, args.number, &xcode), &app)?;
    let licences = app.join("assets").join("licenze").join("librerie.txt");
    let count = licences::write_for_app(&licences, kind.triple, PACKAGE)?;
    println!("licences of {count} libraries");
    let named = anonymous::whatever_names(&app, &root)?;
    ensure!(named.is_empty(), "these name a folder of this computer: {named:?}");

    // An app without these can be tried all the same, and a Mac is far away: so they stop nothing.
    for mut step in pictures(&root, kind, &built, &app) {
        if let Err(error) = proc::capture(&mut step) {
            warn(&format!("the app has no icon and no start picture: {error:#}"));
            break;
        }
    }
    match proc::capture(&mut borrowed(&app)) {
        Ok(symbols) => {
            for reason in unexplained(&String::from_utf8_lossy(&symbols.stdout), PRIVACY) {
                warn(&format!("the store will ask for a reason: {reason}"));
            }
        }
        Err(error) => warn(&format!(
            "nobody has looked for functions that need a reason: {error:#}"
        )),
    }
    proc::capture(&mut check(&app))?;

    if args.simulator {
        proc::capture(&mut signature(&app))?;
        println!("ready for the simulator: xcrun simctl install booted {}", app.display());
        return Ok(());
    }
    // A third of the program are the names of its functions. Whoever wants to read the report of a crash finds them in the folder of the build.
    if let Err(error) = proc::capture(&mut strip(&app)) {
        warn(&format!("the app is larger than it has to be: {error:#}"));
    }
    let ipa = dist.join(IPA);
    pack(&built.join("app"), &ipa)?;
    files::remove_folder(&built.join("app"))?;
    let size = std::fs::metadata(&ipa)?.len() as f64 / 1e6;
    println!(
        "ready to be signed, before that no device takes it: {} ({size:.0} MB)",
        ipa.display()
    );
    Ok(())
}

/// On GitHub this comes to the top of the page of the run.
fn warn(text: &str) {
    let mark = match std::env::var_os("GITHUB_ACTIONS") {
        Some(_) => "::warning::",
        None => "WARNING: ",
    };
    println!("{mark}{text}");
}

/// What Xcode says about itself and about this Mac.
#[derive(Debug, Default, PartialEq)]
struct Xcode {
    /// Version and build of the libraries: `26.5` and `23F73`.
    sdk: [String; 2],
    /// The same for Xcode, as it writes them itself: `2660` and `17G5`.
    xcode: [String; 2],
    mac: String,
}

impl Xcode {
    fn find(kind: &Kind) -> Result<Self> {
        let needed = format!(
            "this computer cannot make the app for iPhone and iPad: that takes a Mac with Xcode {NEWEST_XCODE} \
             (https://developer.apple.com/xcode), or the workflow .github/workflows/ios.yml on GitHub"
        );
        ensure!(cfg!(target_os = "macos"), needed);
        let ask = |program: &str, words: &[&str]| -> Result<String> {
            let answer = proc::capture(Command::new(program).args(words))?;
            Ok(String::from_utf8_lossy(&answer.stdout).trim().to_owned())
        };
        let version = ask("xcrun", &["--sdk", kind.sdk, "--show-sdk-version"]).context(needed)?;
        refuse_what_is_too_new(&version)?;
        // These only stand in the description of the app.
        let build = ask("xcrun", &["--sdk", kind.sdk, "--show-sdk-build-version"]).unwrap_or_default();
        let itself = ask("xcodebuild", &["-version"]).unwrap_or_default();
        Ok(Self {
            sdk: [version, build],
            xcode: numbers_of(&itself).unwrap_or_default(),
            mac: ask("sw_vers", &["-buildVersion"]).unwrap_or_default(),
        })
    }
}

fn refuse_what_is_too_new(sdk: &str) -> Result<()> {
    let first = sdk.split('.').next().and_then(|number| number.parse::<u32>().ok());
    ensure!(
        first.is_none_or(|first| first <= NEWEST_XCODE),
        "this Xcode makes apps for iOS {sdk}, and with the engine of the game they do not start (plan/batons/4-app-store.md). Name an Xcode \
         {NEWEST_XCODE} that lies beside it: DEVELOPER_DIR=/Applications/Xcode_{NEWEST_XCODE}.app cargo xtask ios"
    );
    Ok(())
}

/// The answer to `xcodebuild -version` are two lines, `Xcode 26.6` and `Build version 17G5`. An app calls them `2660` and `17G5`.
fn numbers_of(answer: &str) -> Option<[String; 2]> {
    let (version, build) = answer.split_once('\n')?;
    let mut numbers = version.strip_prefix("Xcode ")?.trim().split('.');
    let mut next = || numbers.next().unwrap_or("0");
    let version = format!("{:0>2}{}{}", next(), next(), next());
    Some([version, build.trim().strip_prefix("Build version ")?.to_owned()])
}

/// The description of the app without anything left open.
fn info(kind: &Kind, number: Option<u32>, made_with: &Xcode) -> String {
    let version = env!("CARGO_PKG_VERSION");
    let number = number.map_or_else(|| version.to_owned(), |number| number.to_string());
    let [sdk_version, sdk_build] = &made_with.sdk;
    let [xcode, xcode_build] = &made_with.xcode;
    let mut info = INFO.to_owned();
    for (name, value) in [
        ("{version}", version),
        ("{number}", &number),
        ("{oldest}", OLDEST),
        ("{platform}", kind.platform),
        ("{sdk}", kind.sdk),
        ("{sdk-version}", sdk_version),
        ("{sdk-build}", sdk_build),
        ("{xcode}", xcode),
        ("{xcode-build}", xcode_build),
        ("{mac}", &made_with.mac),
    ] {
        info = info.replace(name, value);
    }
    info
}

/// Puts everything into the folder `app` that needs no tool of Xcode. On iOS an app has no folders for programs and resources, so the engine finds
/// `assets` beside the program.
fn fill(root: &Path, program: &Path, info: &str, app: &Path) -> Result<()> {
    files::remove_folder(app)?;
    files::create_folder(app)?;
    let copy = app.join(PROGRAM);
    files::copy(program, &copy)?;
    anonymous::hide_account(&copy)?;
    let assets = app.join("assets");
    site::copy_assets(root, &assets)?;
    files::create_folder(&assets.join("licenze"))?;
    files::copy(
        &root.join("LICENSE-NOTICE.md"),
        &assets.join("licenze").join("thespade.md"),
    )?;
    files::write(&app.join("Info.plist"), info)?;
    files::write(&app.join("PkgInfo"), "APPL????")?;
    files::write(&app.join("PrivacyInfo.xcprivacy"), PRIVACY)
}

/// Icon and start picture: Xcode packs them into one file and says under which names iOS finds the icon. That goes into the description as well.
fn pictures(root: &Path, kind: &Kind, built: &Path, app: &Path) -> [Command; 2] {
    const NAMES: &str = "icon.plist";
    let mut compile = Command::new("xcrun");
    compile.args(["actool", "--compile"]).arg(app);
    compile.args(["--platform", kind.sdk, "--minimum-deployment-target", OLDEST]);
    compile.args(["--target-device", "iphone", "--target-device", "ipad"]);
    compile.args(["--app-icon", "AppIcon", "--output-partial-info-plist"]);
    compile.arg(built.join(NAMES));
    compile.args(["--errors", "--warnings", "--output-format", "human-readable-text"]);
    let package = root.join("xtask").join("package").join("ios");
    compile.arg(package.join("Assets.xcassets"));
    let mut name = Command::new("/usr/libexec/PlistBuddy");
    // The path would need marks around it if there were a space in it.
    name.current_dir(built).args(["-x", "-c", &format!("Merge {NAMES}")]);
    name.arg(app.join("Info.plist"));
    [compile, name]
}

/// Whether iOS can read what the app says about itself.
fn check(app: &Path) -> Command {
    let mut plutil = Command::new("plutil");
    plutil.arg("-lint").arg(app.join("Info.plist"));
    plutil.arg(app.join("PrivacyInfo.xcprivacy"));
    plutil
}

/// Lists what the program takes from the system.
fn borrowed(app: &Path) -> Command {
    let mut nm = Command::new("xcrun");
    nm.args(["nm", "-u"]).arg(app.join(PROGRAM));
    nm
}

/// Which kinds of functions the program uses without a word about it in `privacy`.
fn unexplained(symbols: &str, privacy: &str) -> Vec<&'static str> {
    let used = |name: &&str| symbols.lines().any(|line| line.split_whitespace().last() == Some(name));
    let is_explained =
        |reason: &str| privacy.contains(&format!("<string>NSPrivacyAccessedAPICategory{reason}</string>"));
    let reasons = REASONS.iter().filter(|(_, names)| names.iter().any(used));
    reasons
        .map(|(reason, _)| *reason)
        .filter(|reason| !is_explained(reason))
        .collect()
}

/// Takes the names of all functions out of the program. Every signature comes after this.
fn strip(app: &Path) -> Command {
    let mut strip = Command::new("xcrun");
    strip.arg("strip").arg(app.join(PROGRAM));
    strip
}

/// Even the simulator starts nothing without a signature. This one names nobody.
fn signature(app: &Path) -> Command {
    let mut codesign = Command::new("codesign");
    codesign.args(["--force", "--sign", "-"]).arg(app);
    codesign
}

/// The archive that a device takes, once the app inside is signed.
pub fn pack(stage: &Path, ipa: &Path) -> Result<()> {
    // `zip` would add to the old one.
    if ipa.exists() {
        std::fs::remove_file(ipa).with_context(|| format!("remove {}", ipa.display()))?;
    }
    proc::capture(&mut zip(stage, ipa)).map(drop)
}

fn zip(stage: &Path, ipa: &Path) -> Command {
    let mut zip = Command::new("zip");
    zip.args(["-q", "-r", "-X"]).arg(ipa).arg("Payload").current_dir(stage);
    zip
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the strokes that a Mac puts between folders: these tests also run on Windows, the commands never do.
    fn words(command: &Command) -> String {
        let program = command.get_program().to_string_lossy().into_owned();
        let words = command.get_args().map(|word| word.to_string_lossy().into_owned());
        let words = std::iter::once(program).chain(words).collect::<Vec<_>>().join(" ");
        words.replace(std::path::MAIN_SEPARATOR, "/")
    }

    fn args() -> Args {
        Args {
            simulator: false,
            fast: false,
            number: None,
            build: "elsewhere".into(),
            jobs: None,
        }
    }

    fn xcode() -> Xcode {
        Xcode {
            sdk: ["26.5", "23F73"].map(String::from),
            xcode: ["2660", "17G5"].map(String::from),
            mac: "25G80".into(),
        }
    }

    /// What stands behind a key in one of Apple's files.
    fn value<'a>(file: &'a str, key: &str) -> &'a str {
        let (_, after) = file.split_once(&format!("<key>{key}</key>")).expect(key);
        let after = after.trim_start();
        let end = match after.split(['>', ' ']).next().unwrap() {
            "<array" => "</array>",
            "<dict" => "</dict>",
            tag if tag.ends_with('/') => return &after[..=tag.len()],
            tag => &after[..after.find(&tag.replace('<', "</")).unwrap()],
        };
        match after.find(end) {
            Some(at) if at > 0 => &after[..at + end.len()],
            _ => end.split_once('>').unwrap().1,
        }
    }

    #[test]
    fn the_program_is_built_apart_from_everything_else() {
        let mut args = args();
        let build = args.cargo();
        assert!(
            words(&build).ends_with("build --profile release --package thespade-ios --target aarch64-apple-ios"),
            "{}",
            words(&build)
        );
        let variable = |name: &str| build.get_envs().find(|(key, _)| *key == name).unwrap().1.unwrap();
        assert_eq!(variable("CARGO_TARGET_DIR"), "elsewhere");
        assert_eq!(variable("IPHONEOS_DEPLOYMENT_TARGET"), OLDEST);
        (args.fast, args.jobs) = (true, Some(3));
        let quick = words(&args.cargo());
        assert!(
            quick.contains("--profile web ") && quick.ends_with(" --jobs 3"),
            "{quick}"
        );
        (args.fast, args.simulator, args.jobs) = (false, true, None);
        let virtual_phone = words(&args.cargo());
        assert!(
            virtual_phone.ends_with(
                "build --profile web --package thespade-ios --target aarch64-apple-ios-sim --features testhooks"
            ),
            "{virtual_phone}"
        );
        let manifest = include_str!("../../bins/thespade-ios/Cargo.toml");
        assert!(manifest.contains(&format!("name = \"{PACKAGE}\"")));
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn without_a_mac_it_says_so_in_one_sentence_and_before_the_build() {
        let error = run(&args()).unwrap_err();
        let text = format!("{error:#}");
        assert!(text.contains("a Mac with Xcode 26") && !text.contains('\n'), "{text}");
    }

    /// The next Xcode compiles the game without a word, and the app would end at its start.
    #[test]
    fn an_xcode_that_is_too_new_is_refused_with_the_way_out() {
        for good in ["26.5", "26", "18.5", "?"] {
            refuse_what_is_too_new(good).unwrap();
        }
        let error = refuse_what_is_too_new("27.0").unwrap_err().to_string();
        assert!(error.contains("DEVELOPER_DIR="), "{error}");
    }

    #[test]
    fn xcode_is_described_as_it_describes_itself() {
        for (answer, numbers) in [
            ("Xcode 26.6\nBuild version 17G5\n", ["2660", "17G5"]),
            ("Xcode 26.0.1\nBuild version 17A400", ["2601", "17A400"]),
            ("Xcode 9.4.1\nBuild version 9F2000", ["0941", "9F2000"]),
        ] {
            assert_eq!(numbers_of(answer).unwrap(), numbers, "{answer}");
        }
        assert_eq!(numbers_of("xcode-select: error: no developer tools"), None);
    }

    #[test]
    fn the_description_leaves_nothing_open_and_fits_to_what_is_built() {
        for (kind, number, build) in [(&DEVICE, None, env!("CARGO_PKG_VERSION")), (&SIMULATOR, Some(7), "7")] {
            let info = info(kind, number, &xcode());
            assert!(!info.contains(['{', '}']), "{info}");
            let string = |key: &str| value(&info, key);
            assert_eq!(string("CFBundleExecutable"), PROGRAM);
            assert_eq!(string("CFBundleShortVersionString"), env!("CARGO_PKG_VERSION"));
            assert_eq!(string("CFBundleVersion"), build);
            assert_eq!(string("MinimumOSVersion"), OLDEST);
            assert_eq!(string("DTSDKName"), format!("{}26.5", kind.sdk));
            assert_eq!(string("DTPlatformName"), kind.sdk);
            assert!(string("CFBundleSupportedPlatforms").contains(&format!("<string>{}</string>", kind.platform)));
            assert_eq!(string("DTXcode"), "2660");
        }
    }

    /// The same app as on Android for everybody who looks for it, on its side, and without a single question to the player.
    #[test]
    fn the_app_has_its_name_lies_on_its_side_and_asks_for_nothing() {
        let android = include_str!("../package/android/AndroidManifest.xml");
        assert!(android.contains(&format!("package=\"{}\"", value(INFO, "CFBundleIdentifier"))));
        let names = include_str!("../package/android/res/values/values.xml");
        assert!(names.contains(&format!(">{}</string>", value(INFO, "CFBundleDisplayName"))));
        for key in [
            "UISupportedInterfaceOrientations",
            "UISupportedInterfaceOrientations~ipad",
        ] {
            let ways = value(INFO, key);
            assert_eq!(ways.matches("<string>").count(), 2, "{ways}");
            assert_eq!(ways.matches("UIInterfaceOrientationLandscape").count(), 2, "{ways}");
        }
        for language in ["it", "en", "es"] {
            assert!(value(INFO, "CFBundleLocalizations").contains(&format!("<string>{language}</string>")));
        }
        assert_eq!(value(INFO, "ITSAppUsesNonExemptEncryption"), "<false/>");
        assert_eq!(value(INFO, "UIRequiresFullScreen"), "<true/>");
        assert!(!INFO.contains("UsageDescription") && !INFO.contains("UIBackgroundModes"));
        // The engine opens its window in the old way (`NEWEST_XCODE`).
        assert!(!INFO.contains("UIApplicationSceneManifest"));
    }

    #[test]
    fn nothing_is_collected_and_every_reason_that_the_store_wants_is_given() {
        assert_eq!(value(PRIVACY, "NSPrivacyTracking"), "<false/>");
        assert_eq!(value(PRIVACY, "NSPrivacyCollectedDataTypes"), "<array/>");
        let used = "_UIApplicationMain\n                 U _statfs\n_mach_absolute_time\n_lstat\n_statistics\n";
        assert_eq!(unexplained(used, PRIVACY), Vec::<&str>::new());
        assert_eq!(unexplained(used, ""), ["FileTimestamp", "SystemBootTime", "DiskSpace"]);
        assert_eq!(
            unexplained("                 U _OBJC_CLASS_$_NSUserDefaults\n", PRIVACY),
            ["UserDefaults"]
        );
        assert_eq!(unexplained("_statistics\n_my_stat\n", ""), Vec::<&str>::new());
    }

    /// `tools/ios_pictures.py` makes them. The store refuses an icon of another size, and one that knows transparency.
    #[test]
    fn icon_and_start_picture_are_there_under_the_names_that_the_app_uses() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("package/ios/Assets.xcassets");
        let start = value(INFO, "UILaunchScreen");
        assert!(start.contains("<string>Night</string>") && start.contains("<string>Emblem</string>"));
        for (part, list) in [
            ("AppIcon.appiconset", "images"),
            ("Emblem.imageset", "images"),
            ("Night.colorset", "colors"),
        ] {
            let contents = std::fs::read(folder.join(part).join("Contents.json")).unwrap();
            let contents: serde_json::Value = serde_json::from_slice(&contents).unwrap();
            let entries = contents[list].as_array().unwrap();
            assert!(!entries.is_empty());
            for file in entries.iter().filter_map(|entry| entry["filename"].as_str()) {
                assert!(folder.join(part).join(file).exists(), "{part}/{file} is missing");
            }
        }
        let icon = std::fs::read(folder.join("AppIcon.appiconset/AppIcon.png")).unwrap();
        assert_eq!(icon[..8], *b"\x89PNG\r\n\x1a\n");
        let side = |at: usize| u32::from_be_bytes(icon[at..at + 4].try_into().unwrap());
        assert_eq!([side(16), side(20)], [1024; 2]);
        assert_eq!(
            icon[24..26],
            [8, 2],
            "eight bits for each of three colours and nothing else"
        );
    }

    #[test]
    fn xcode_gets_the_pictures_and_the_description_gets_their_names() {
        let (root, built, app) = (
            Path::new("root"),
            Path::new("built"),
            Path::new("built/app/TheSpade.app"),
        );
        let [compile, name] = pictures(root, &SIMULATOR, built, app);
        assert_eq!(
            words(&compile),
            "xcrun actool --compile built/app/TheSpade.app --platform iphonesimulator --minimum-deployment-target 16.0 --target-device iphone \
             --target-device ipad --app-icon AppIcon --output-partial-info-plist built/icon.plist --errors --warnings --output-format \
             human-readable-text root/xtask/package/ios/Assets.xcassets"
        );
        assert_eq!(
            words(&name),
            "/usr/libexec/PlistBuddy -x -c Merge icon.plist built/app/TheSpade.app/Info.plist"
        );
        assert_eq!(name.get_current_dir(), Some(built));
    }

    #[test]
    fn an_archive_for_a_device_begins_with_the_folder_that_it_looks_for() {
        let zip = zip(Path::new("stage"), Path::new("/dist/game.ipa"));
        assert_eq!(words(&zip), "zip -q -r -X /dist/game.ipa Payload");
        assert_eq!(zip.get_current_dir(), Some(Path::new("stage")));
    }

    #[test]
    fn the_app_holds_everything_beside_its_program_and_names_nobody() {
        let folder = tempfile::tempdir().unwrap();
        let (root, app) = (folder.path().join("project"), folder.path().join("stage").join(APP));
        let home = std::env::home_dir().unwrap();
        let source = format!("{}/.cargo/registry/engine.rs", home.display());
        for (file, content) in [
            ("LICENSE-NOTICE.md", "ours"),
            ("assets/characters/ambra.glb", "Ambra"),
            ("assets/vendor/raw.zip", "raw"),
            ("target/thespade-ios", source.as_str()),
        ] {
            let file = root.join(file);
            files::create_folder(file.parent().unwrap()).unwrap();
            files::write(&file, content).unwrap();
        }
        files::create_folder(&app.join("old")).unwrap();
        fill(&root, &root.join("target/thespade-ios"), "<plist/>", &app).unwrap();
        let mut names: Vec<_> = std::fs::read_dir(&app)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["Info.plist", "PkgInfo", "PrivacyInfo.xcprivacy", "TheSpade", "assets"]
        );
        assert!(app.join("assets/characters/ambra.glb").exists());
        assert!(app.join("assets/licenze/thespade.md").exists());
        assert!(!app.join("assets/vendor").exists());
        assert!(anonymous::whatever_names(&app, &root).unwrap().is_empty());
    }
}
