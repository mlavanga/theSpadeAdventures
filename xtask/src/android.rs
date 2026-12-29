//! The app for Android as one file to pass on: `dist/TheSpade-android.apk`, for phones and tablets with a 64-bit ARM processor and Android 9 or
//! newer. There is no Java in it and no Gradle behind it: the tools of the Android SDK put the library, the assets and the description of the app
//! in `package/android` together, and sign it with the key of the game, which only its owner has, or with the one that the SDK makes for every
//! computer.
//!
//! Google Play takes no apps but bundles, out of which it makes an app for each kind of device: `--bundle` makes `dist/TheSpade-android.aab` out
//! of the same parts.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

use crate::{anonymous, files, licences, native, proc, site};

/// A kind of processor: its name for the compiler, and the folder where Android looks for its libraries.
#[derive(Clone, Copy)]
struct Chip(&'static str, &'static str);
const PHONE: Chip = Chip("aarch64-linux-android", "lib/arm64-v8a");
const EMULATOR: Chip = Chip("x86_64-linux-android", "lib/x86_64");

const PACKAGE: &str = "thespade-android";
/// The description of the app calls it `thespade_android`.
const LIBRARY: &str = "libthespade_android.so";
/// Android 9. Whatever is newer than this in the system, the library must not need.
const OLDEST: u32 = 28;

/// The parts of the SDK: folder, name for `sdkmanager`, the oldest version that will do, and the one to install.
const COMPILERS: Part = Part("ndk", "ndk;", &[28], "29.0.14206865");
/// Before version 35 `zipalign` does not know the memory pages of new phones.
const BUILD_TOOLS: Part = Part("build-tools", "build-tools;", &[35], "35.0.0");
/// The first one that is known to have a name for every change of the phone that must not start the app again.
const PLATFORM: Part = Part("platforms", "platforms;android-", &[36], "36");

#[derive(clap::Args)]
pub struct Args {
    /// The app for a script: it obeys commands (crates/app/src/hooks.rs), and `adb shell run-as` may look into its folder.
    /// Becomes dist/TheSpade-android-test.apk
    #[arg(long)]
    test: bool,
    /// The same for the virtual phone on this computer, which has to translate the app for phones and is ten times slower with it.
    /// Becomes dist/TheSpade-android-emulator.apk
    #[arg(long, conflicts_with = "test")]
    emulator: bool,
    /// The bundle for Google Play as well: dist/TheSpade-android.aab. The variable BUNDLETOOL names Google's tool for it
    #[arg(long, conflicts_with_all = ["test", "emulator"])]
    bundle: bool,
    /// The bundle under another package name, because Google Play never gives a name that was used once to another app.
    /// Such an app lies on a phone beside the one from GitHub, with saved games of its own
    #[arg(long, requires = "bundle")]
    bundle_name: Option<String>,
    /// Without the optimisation of the game as a whole, which takes half an hour of work each time: for trials, because the game runs slower.
    /// The first time everything is compiled for it once more
    #[arg(long)]
    fast: bool,
    /// Folder for the build, which takes about 6 GB
    #[arg(long, default_value = native::CROSS)]
    build: PathBuf,
    /// Compile so many things at once. Without it: as cargo likes
    #[arg(long, short)]
    jobs: Option<u32>,
}

impl Args {
    fn chip(&self) -> Chip {
        if self.emulator { EMULATOR } else { PHONE }
    }

    fn is_for_scripts(&self) -> bool {
        self.test || self.emulator
    }

    /// `web` has no optimisation of the game as a whole.
    fn profile(&self) -> &'static str {
        if self.fast || self.emulator { "web" } else { "release" }
    }

    fn app(&self) -> &'static str {
        match (self.emulator, self.test) {
            (true, _) => "TheSpade-android-emulator.apk",
            (_, true) => "TheSpade-android-test.apk",
            _ => "TheSpade-android.apk",
        }
    }
}

pub fn run(args: &Args) -> Result<()> {
    let tools = Tools::find(args.chip())?;
    make(&tools, args, &proc::root().join("dist"))
}

/// The same for whoever packs for all the others: `out` gets the app if this computer can make it.
pub fn run_if_possible(out: &Path, fast: bool) -> Result<()> {
    let args = Args {
        test: false,
        emulator: false,
        bundle: false,
        bundle_name: None,
        fast,
        build: native::CROSS.into(),
        jobs: None,
    };
    match Tools::find(args.chip()) {
        Ok(tools) => make(&tools, &args, out),
        Err(missing) => {
            println!("without the app for Android: {missing:#}");
            Ok(())
        }
    }
}

fn make(tools: &Tools, args: &Args, out: &Path) -> Result<()> {
    let Chip(triple, place) = tools.chip;
    // Asked before the build, for nobody wants to hear half an hour later that something is missing.
    let bundletool = args.bundle.then(bundletool).transpose()?;
    let end = match args.profile() {
        "release" => ". At the end the game is optimised as a whole: for minutes nothing seems to happen",
        _ => "",
    };
    println!("{PACKAGE} for {triple}{end}");
    proc::run(&mut tools.build(args))?;
    let root = proc::root();
    // Beside the library, because it is large and nobody needs it afterwards.
    let built = root.join(&args.build).join(triple);
    let stage = built.join("app");
    let library = built.join(args.profile()).join(LIBRARY);
    let app = out.join(args.app());
    files::create_folder(out)?;
    fill(&root, &library, &stage, place)?;
    proc::capture(&mut tools.strip(&stage.join(place).join(LIBRARY)))?;
    let count = licences::write_for_app(
        &stage.join("assets").join("licenze").join("librerie.txt"),
        triple,
        PACKAGE,
    )?;
    println!("licences of {count} libraries");
    let named = anonymous::whatever_names(&stage, &root)?;
    ensure!(named.is_empty(), "these name a folder of this computer: {named:?}");
    let key = Key::of_this_computer()?;
    for mut step in tools.pack(&root, &stage, args.is_for_scripts(), &key, &app) {
        proc::capture(&mut step)?;
    }
    println!(
        "ready to be copied to a phone: {} ({:.0} MB), signed with {}",
        app.display(),
        megabytes(&app)?,
        key.name()
    );
    if let Some(bundletool) = bundletool {
        let bundle = out.join("TheSpade-android.aab");
        let name = args.bundle_name.as_deref();
        tools.bundle(&root, &stage, name, &key, &bundletool, &bundle)?;
        let signed = match key.password_file {
            Some(_) => format!("signed with {}", key.name()),
            None => format!("without a signature, and Google wants one: {KEY} names the key"),
        };
        println!(
            "for Google Play: {} ({:.0} MB){}, {signed}",
            bundle.display(),
            megabytes(&bundle)?,
            name.map(|name| format!(" as {name}")).unwrap_or_default()
        );
    }
    files::remove_folder(&stage)
}

fn megabytes(file: &Path) -> Result<f64> {
    let about = std::fs::metadata(file).with_context(|| file.display().to_string())?;
    Ok(about.len() as f64 / 1e6)
}

/// Puts everything into the folder `stage` that becomes a part of the app.
fn fill(root: &Path, library: &Path, stage: &Path, place: &str) -> Result<()> {
    files::remove_folder(stage)?;
    files::create_folder(&stage.join(place))?;
    let copy = stage.join(place).join(LIBRARY);
    files::copy(library, &copy)?;
    anonymous::hide_account(&copy)?;
    let assets = stage.join("assets");
    site::copy_assets(root, &assets)?;
    files::create_folder(&assets.join("licenze"))?;
    files::copy(
        &root.join("LICENSE-NOTICE.md"),
        &assets.join("licenze").join("thespade.md"),
    )
}

/// A part of the SDK.
struct Part(&'static str, &'static str, &'static [u32], &'static str);

impl Part {
    /// The newest one that is installed and new enough.
    fn newest(&self, sdk: &Path) -> Option<PathBuf> {
        let Self(folder, _, oldest, _) = self;
        let entries = std::fs::read_dir(sdk.join(folder)).ok()?;
        let folders = entries.filter_map(|entry| Some(entry.ok()?.path()));
        let versions = folders.filter_map(|folder| Some((version(&folder)?, folder)));
        let new_enough = versions.filter(|(version, _)| version.as_slice() >= *oldest);
        new_enough.max().map(|(_, folder)| folder)
    }

    /// As `sdkmanager` calls it.
    fn name(&self) -> String {
        format!("\"{}{}\"", self.1, self.3)
    }
}

/// `35.0.0` or `android-36`. Previews, such as `36.0.0-rc1`, have none.
fn version(folder: &Path) -> Option<Vec<u32>> {
    let name = folder.file_name()?.to_str()?;
    let numbers = name.strip_prefix("android-").unwrap_or(name).split('.');
    numbers.map(|number| number.parse().ok()).collect()
}

/// What makes an app on this computer.
struct Tools {
    chip: Chip,
    /// `aapt2`, `zipalign` and `apksigner`
    build_tools: PathBuf,
    /// The system as the app sees it.
    platform: PathBuf,
    /// Programs of the NDK.
    compilers: PathBuf,
}

impl Tools {
    /// Or one line about everything that is missing, with the commands that install it. Whoever asks before the build does not wait half an
    /// hour for the answer.
    fn find(chip: Chip) -> Result<Self> {
        let sdk = sdk();
        let has = |program: &str, question: &str| proc::capture(Command::new(program).arg(question)).is_ok();
        let mut missing = Vec::new();
        let tools = Self::in_sdk(chip, sdk.as_deref(), &mut missing);
        if let Err(error) = native::require_installed(&[chip.0]) {
            missing.push(error.to_string());
        }
        if !has("java", "-version") || !has("keytool", "-help") {
            missing.push("Java, which signs the app: https://adoptium.net".into());
        }
        if !has("zip", "-v") {
            missing.push("the program zip, from the packages of this system".into());
        }
        match tools {
            Some(tools) if missing.is_empty() => Ok(tools),
            _ => bail!(
                "this computer cannot make the app for Android yet. What is missing: {}",
                missing.join("; ")
            ),
        }
    }

    fn in_sdk(chip: Chip, sdk: Option<&Path>, missing: &mut Vec<String>) -> Option<Self> {
        let parts = [COMPILERS, BUILD_TOOLS, PLATFORM];
        let found = parts.each_ref().map(|part| part.newest(sdk?));
        let names = parts.iter().zip(&found).filter(|(_, found)| found.is_none());
        let names: Vec<_> = names.map(|(part, _)| part.name()).collect();
        if !names.is_empty() {
            let place = match sdk {
                Some(sdk) => format!("the Android SDK in {} lacks a part", sdk.display()),
                None => {
                    "the Android SDK (https://developer.android.com/studio, and ANDROID_HOME names its folder)".into()
                }
            };
            missing.push(format!("{place}: sdkmanager {}", names.join(" ")));
        }
        let [compilers, build_tools, platform] = found;
        // One folder for each kind of computer, and only the one for this computer is there.
        let compilers = compilers?.join("toolchains").join("llvm").join("prebuilt");
        let compilers = std::fs::read_dir(compilers)
            .ok()?
            .find_map(|entry| Some(entry.ok()?.path().join("bin")))?;
        Some(Self {
            chip,
            build_tools: build_tools?,
            platform: platform?.join("android.jar"),
            compilers,
        })
    }

    fn compiler(&self, language: &str) -> PathBuf {
        let end = if cfg!(windows) { ".cmd" } else { "" };
        self.compilers.join(format!("{}{OLDEST}-{language}{end}", self.chip.0))
    }

    /// The cargo call that builds the library.
    fn build(&self, args: &Args) -> Command {
        let triple = self.chip.0;
        let mut cargo = proc::cargo();
        cargo.arg("build");
        cargo.args(["--profile", args.profile(), "--package", PACKAGE, "--target", triple]);
        cargo.env("CARGO_TARGET_DIR", &args.build);
        if args.is_for_scripts() {
            cargo.args(["--features", "testhooks"]);
        }
        if let Some(jobs) = args.jobs {
            cargo.args(["--jobs", &jobs.to_string()]);
        }
        let name = triple.replace('-', "_");
        // SQLite is written in C.
        cargo.env(format!("CC_{name}"), self.compiler("clang"));
        cargo.env(format!("CXX_{name}"), self.compiler("clang++"));
        cargo.env(format!("AR_{name}"), self.compilers.join(tool("llvm-ar")));
        cargo.env(
            format!("CARGO_TARGET_{}_LINKER", name.to_uppercase()),
            self.compiler("clang"),
        );
        cargo
    }

    /// Takes the names of all functions out of a library, which are half of it.
    fn strip(&self, library: &Path) -> Command {
        let mut strip = Command::new(self.compilers.join(tool("llvm-strip")));
        strip.arg("--strip-unneeded").arg(library);
        strip
    }

    fn program(&self, name: &str) -> Command {
        Command::new(self.build_tools.join(tool(name)))
    }

    /// Packs the description of the app with its version, its icon and its name. The pictures have to be compiled by then.
    fn link(&self, root: &Path, stage: &Path, out: &Path) -> Command {
        let mut link = self.program("aapt2");
        link.arg("link").arg("-I").arg(&self.platform);
        link.arg("--manifest").arg(about(root).join("AndroidManifest.xml"));
        link.args([
            "--version-name",
            env!("CARGO_PKG_VERSION"),
            "--version-code",
            &code(env!("CARGO_PKG_VERSION")),
        ]);
        link.arg("-o").arg(out).arg(stage.join(PICTURES));
        link
    }

    /// The steps from the folder `stage` to the finished and tested app, one after another.
    fn pack(&self, root: &Path, stage: &Path, is_test: bool, key: &Key, app: &Path) -> Vec<Command> {
        let [raw, straight] = ["raw.apk", "straight.apk"].map(|name| stage.join(name));
        let program = |name: &str| self.program(name);

        let mut compile = program("aapt2");
        compile
            .arg("compile")
            .arg("--dir")
            .arg(about(root).join("res"))
            .arg("-o")
            .arg(stage.join(PICTURES));
        let mut link = self.link(root, stage, &raw);
        link.arg("-A").arg(stage.join("assets"));
        if is_test {
            link.arg("--debug-mode");
        }
        // Not compressed: so Android need not unpack it first, and maps it into the memory as it lies there.
        let mut add = Command::new("zip");
        add.args(["-q", "-0", "-X", "raw.apk"])
            .arg(format!("{}/{LIBRARY}", self.chip.1))
            .current_dir(stage);
        let pages = ["-P", "16"];
        let mut align = program("zipalign");
        align.args(pages).args(["-f", "4"]).arg(&raw).arg(&straight);
        let mut sign = program("apksigner");
        sign.arg("sign").arg("--ks").arg(&key.store);
        sign.arg("--ks-pass").arg(key.password());
        // It would lie beside the app as a file of its own, which nobody passes on.
        sign.args(["--v4-signing-enabled", "false"]);
        sign.arg("--out").arg(app).arg(&straight);
        let mut verify = program("apksigner");
        verify.arg("verify").arg(app);
        let mut check = program("zipalign");
        check.arg("-c").args(pages).arg("4").arg(app);
        vec![compile, link, add, align, sign, verify, check]
    }

    /// The bundle for Google Play out of the same folder, once the app is packed, if need be under another package `name`. The tool of Google wants
    /// the description in a format of its own and says whether the bundle is whole.
    fn bundle(
        &self,
        root: &Path,
        stage: &Path,
        name: Option<&str>,
        key: &Key,
        bundletool: &Path,
        bundle: &Path,
    ) -> Result<()> {
        let [described, description] = ["described.zip", "AndroidManifest.xml"];
        let mut describe = self.link(root, stage, &stage.join(described));
        describe.arg("--proto-format");
        if let Some(name) = name {
            // Pictures and names of the app belong to its package as well.
            for part in ["manifest", "resources"] {
                describe.arg(format!("--rename-{part}-package")).arg(name);
            }
        }
        proc::capture(&mut describe)?;
        proc::capture(
            java_program("sun.tools.jar.Main")
                .args(["-xf", described])
                .current_dir(stage),
        )?;
        files::create_folder(&stage.join("manifest"))?;
        std::fs::rename(stage.join(description), stage.join("manifest").join(description))
            .context("the description of the app is missing")?;
        let parts = ["manifest", "resources.pb", "res", "assets", "lib"];
        let mut zip = Command::new("zip");
        zip.args(["-q", "-r", "-D", "-X", "base.zip"]).args(parts);
        proc::capture(zip.current_dir(stage))?;

        let tool = |command: &str, files: &[(&str, &Path)]| {
            let mut tool = Command::new("java");
            tool.arg("-jar").arg(bundletool).arg(command);
            for (name, file) in files {
                let mut word = std::ffi::OsString::from(format!("--{name}="));
                word.push(file);
                tool.arg(word);
            }
            tool
        };
        let parts: [(&str, &Path); 3] = [
            ("modules", &stage.join("base.zip")),
            ("config", &about(root).join("bundle.json")),
            ("output", bundle),
        ];
        proc::capture(tool("build-bundle", &parts).arg("--overwrite"))?;
        proc::capture(&mut tool("validate", &[("bundle", bundle)]))?;
        if let Some(password_file) = &key.password_file {
            proc::capture(&mut key.sign(password_file, bundle))?;
            let answer = proc::capture(java_program(SIGNER).arg("-verify").arg(bundle))?;
            let answer = String::from_utf8_lossy(&answer.stdout).into_owned();
            ensure!(answer.contains("jar verified"), "the signature is not valid: {answer}");
        }
        Ok(())
    }
}

/// The pictures and names of the app as Android wants them.
const PICTURES: &str = "pictures.zip";

/// The folder with everything that Android has to know about the app.
fn about(root: &Path) -> PathBuf {
    root.join("xtask").join("package").join("android")
}

/// A program that is a part of Java. Not every system has a command for it.
fn java_program(name: &str) -> Command {
    let mut java = Command::new("java");
    java.arg("-m").arg(format!("jdk.jartool/{name}"));
    java
}

/// Signs what is no app yet. `apksigner` takes only apps.
const SIGNER: &str = "sun.security.tools.jarsigner.Main";

/// Names the file with the tool that makes bundles. It is no part of the SDK.
const BUNDLETOOL: &str = "BUNDLETOOL";

fn bundletool() -> Result<PathBuf> {
    let file = std::env::var_os(BUNDLETOOL).map(PathBuf::from);
    file.filter(|file| file.is_file()).with_context(|| {
        format!(
            "a bundle needs the file bundletool-all-<version>.jar from https://github.com/google/bundletool/releases, and the variable \
             {BUNDLETOOL} has to name it"
        )
    })
}

/// File name of a program of the SDK.
fn tool(name: &str) -> String {
    match name {
        _ if !cfg!(windows) => name.into(),
        "apksigner" => format!("{name}.bat"),
        _ => format!("{name}.exe"),
    }
}

/// The folder that the usual variables name, or the one where Android Studio puts it.
fn sdk() -> Option<PathBuf> {
    let named = ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
        .into_iter()
        .filter_map(std::env::var_os);
    let home = std::env::home_dir();
    let usual = [
        ["Android", "Sdk"].as_slice(),
        &["Library", "Android", "sdk"],
        &["AppData", "Local", "Android", "Sdk"],
    ];
    let usual = usual
        .into_iter()
        .filter_map(|folders| Some(home.as_ref()?.join(folders.iter().collect::<PathBuf>())));
    named.map(PathBuf::from).chain(usual).find(|folder| folder.is_dir())
}

/// Android replaces an app only by one with the same number or a higher one.
fn code(version: &str) -> String {
    let numbers = version.split('.').map(|number| number.parse().unwrap_or(0_u32));
    numbers.fold(0, |code, number| code * 100 + number).to_string()
}

/// File with the key of the game. Only its owner has it, and it lies outside of git.
const KEY: &str = "THESPADE_KEY";
/// File with the password for it.
const PASSWORD: &str = "THESPADE_KEY_PASSWORD_FILE";

/// What an app is signed with. A phone replaces an app only by one with the same key, so it has to be kept.
#[derive(Debug)]
struct Key {
    store: PathBuf,
    /// Its name in the store.
    alias: &'static str,
    /// None: the key that the tools of Android make for whoever tries out apps. It belongs to nobody by name, phones accept it, and every
    /// store refuses it. Its password is known to everybody.
    password_file: Option<PathBuf>,
}

impl Key {
    fn of_this_computer() -> Result<Self> {
        match Self::named(|name| std::env::var_os(name).map(PathBuf::from))? {
            Some(key) => Ok(key),
            None => Self::for_trials(),
        }
    }

    /// The key of the game, if somebody names it. A name that leads nowhere is a mistake: nobody shall pass on an app with another key than
    /// the one he believes in.
    fn named(variable: impl Fn(&str) -> Option<PathBuf>) -> Result<Option<Self>> {
        let (store, password_file) = match (variable(KEY), variable(PASSWORD)) {
            (None, None) => return Ok(None),
            (Some(store), Some(password_file)) => (store, password_file),
            _ => bail!("{KEY} names the file with the key, {PASSWORD} the file with its password: both or none"),
        };
        for file in [&store, &password_file] {
            ensure!(file.is_file(), "there is no file {}", file.display());
        }
        Ok(Some(Self {
            store,
            alias: "thespade",
            password_file: Some(password_file),
        }))
    }

    fn for_trials() -> Result<Self> {
        let home = std::env::home_dir().context("this system names no home folder")?;
        let store = home.join(".android").join("debug.keystore");
        if !store.exists() {
            println!("a new key to sign apps with: {}", store.display());
            files::create_folder(&home.join(".android"))?;
            proc::capture(&mut new_key(&store))?;
        }
        Ok(Self {
            store,
            alias: FOR_TRIALS,
            password_file: None,
        })
    }

    /// For everything that is no app.
    fn sign(&self, password_file: &Path, file: &Path) -> Command {
        let mut sign = java_program(SIGNER);
        sign.arg("-keystore").arg(&self.store);
        sign.arg("-storepass:file").arg(password_file);
        sign.args(["-sigalg", "SHA256withRSA", "-digestalg", "SHA-256"]);
        sign.arg(file).arg(self.alias);
        sign
    }

    /// For `apksigner`. It reads the file itself, so nobody sees the password in the list of programs.
    fn password(&self) -> std::ffi::OsString {
        let Some(file) = &self.password_file else {
            return "pass:android".into();
        };
        let mut words = std::ffi::OsString::from("file:");
        words.push(file);
        words
    }

    fn name(&self) -> &'static str {
        match self.password_file {
            Some(_) => "the key of the game",
            None => "the key for trials of this computer, which every store refuses",
        }
    }
}

/// As the tools of Android call it.
const FOR_TRIALS: &str = "androiddebugkey";

fn new_key(key: &Path) -> Command {
    let mut keytool = Command::new("keytool");
    keytool.arg("-genkeypair").arg("-keystore").arg(key);
    keytool.args(["-storepass", "android", "-keypass", "android", "-alias", FOR_TRIALS]);
    keytool.args(["-keyalg", "RSA", "-keysize", "2048", "-validity", "10950"]);
    keytool.args(["-dname", "CN=Android Debug, O=Android, C=US"]);
    keytool
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(root: &Path, name: &str) {
        files::create_folder(&root.join(name)).unwrap();
    }

    fn words(command: &Command) -> String {
        let words = command.get_args().map(|word| word.to_string_lossy().into_owned());
        words.collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn what_is_missing_is_named_in_one_line_with_the_command_that_installs_it() {
        let sdk = tempfile::tempdir().unwrap();
        let mut missing = Vec::new();
        assert!(Tools::in_sdk(PHONE, None, &mut missing).is_none());
        assert!(
            missing[0].contains("https://developer.android.com/studio"),
            "{missing:?}"
        );
        missing.clear();
        for old in [
            "ndk/27.2.12479018",
            "build-tools/33.0.0",
            "build-tools/36.0.0-rc1",
            "platforms/android-34",
        ] {
            folder(sdk.path(), old);
        }
        assert!(Tools::in_sdk(PHONE, Some(sdk.path()), &mut missing).is_none());
        let [line] = missing.as_slice() else {
            panic!("{missing:?}")
        };
        let command = r#"sdkmanager "ndk;29.0.14206865" "build-tools;35.0.0" "platforms;android-36""#;
        assert!(line.ends_with(command) && !line.contains('\n'), "{line}");
        missing.clear();
        folder(
            sdk.path(),
            "ndk/29.0.14206865/toolchains/llvm/prebuilt/linux-x86_64/bin",
        );
        folder(sdk.path(), "platforms/android-36");
        assert!(Tools::in_sdk(PHONE, Some(sdk.path()), &mut missing).is_none());
        assert!(
            missing[0].ends_with(r#": sdkmanager "build-tools;35.0.0""#),
            "{missing:?}"
        );
    }

    #[test]
    fn the_newest_tools_are_taken() {
        let sdk = tempfile::tempdir().unwrap();
        for name in [
            "ndk/28.0.12433566",
            "ndk/29.0.14206865/toolchains/llvm/prebuilt/linux-x86_64/bin",
            "build-tools/35.0.0",
            "build-tools/100.0.1",
            "build-tools/debian",
            "platforms/android-36",
            "platforms/android-9",
        ] {
            folder(sdk.path(), name);
        }
        let mut missing = Vec::new();
        let tools = Tools::in_sdk(PHONE, Some(sdk.path()), &mut missing).unwrap();
        assert!(missing.is_empty());
        assert!(
            tools
                .compilers
                .ends_with("29.0.14206865/toolchains/llvm/prebuilt/linux-x86_64/bin")
        );
        assert!(tools.build_tools.ends_with("100.0.1"));
        assert!(tools.platform.ends_with("android-36/android.jar"));
    }

    fn tools(chip: Chip) -> Tools {
        Tools {
            chip,
            build_tools: "tools".into(),
            platform: "android.jar".into(),
            compilers: "ndk".into(),
        }
    }

    #[test]
    fn the_library_is_built_apart_from_everything_else() {
        let mut args = Args {
            test: false,
            emulator: false,
            bundle: false,
            bundle_name: None,
            fast: false,
            build: "elsewhere".into(),
            jobs: None,
        };
        let tools = |args: &Args| tools(args.chip());
        let build = tools(&args).build(&args);
        assert_eq!(
            words(&build),
            "build --profile release --package thespade-android --target aarch64-linux-android"
        );
        let variable = |name: &str| {
            build
                .get_envs()
                .find(|(key, _)| *key == name)
                .unwrap()
                .1
                .unwrap()
                .to_owned()
        };
        assert_eq!(variable("CARGO_TARGET_DIR"), "elsewhere");
        let linker = variable("CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER");
        assert!(
            linker.to_string_lossy().contains("aarch64-linux-android28-clang"),
            "{linker:?}"
        );
        (args.test, args.jobs) = (true, Some(4));
        assert!(words(&tools(&args).build(&args)).ends_with("--features testhooks --jobs 4"));
        (args.test, args.fast) = (false, true);
        let quick = words(&tools(&args).build(&args));
        assert!(quick.starts_with("build --profile web"), "{quick}");
        (args.test, args.fast, args.emulator) = (false, false, true);
        let virtual_phone = words(&tools(&args).build(&args));
        assert_eq!(
            virtual_phone,
            "build --profile web --package thespade-android --target x86_64-linux-android --features testhooks --jobs 4"
        );
    }

    /// The last two steps are those that a phone would do: it refuses an app without a valid signature, and new ones refuse a library that does
    /// not begin at a page of 16 KB.
    #[test]
    fn an_app_is_signed_last_and_then_tested() {
        let steps = |is_test, key: &Key| {
            let steps = tools(PHONE).pack(
                Path::new("root"),
                Path::new("stage"),
                is_test,
                key,
                Path::new("game.apk"),
            );
            steps.iter().map(words).collect::<Vec<_>>()
        };
        let mut key = Key {
            store: "key".into(),
            alias: FOR_TRIALS,
            password_file: None,
        };
        let list = steps(false, &key);
        let begins: Vec<_> = list.iter().filter_map(|step| step.split(' ').next()).collect();
        assert_eq!(
            begins,
            ["compile", "link", "-q", "-P", "sign", "verify", "-c"],
            "{list:?}"
        );
        assert_eq!(list[6], "-c -P 16 4 game.apk");
        assert!(list[2].starts_with("-q -0 "), "the library is compressed: {}", list[2]);
        assert!(
            !list[1].contains("--debug-mode"),
            "nobody shall look into the app of a player"
        );
        assert!(steps(true, &key)[1].contains("--debug-mode"));
        assert!(
            list[4].starts_with("sign --ks key --ks-pass pass:android "),
            "{}",
            list[4]
        );
        key.password_file = Some("secret.txt".into());
        let sign = &steps(false, &key)[4];
        assert!(sign.starts_with("sign --ks key --ks-pass file:secret.txt "), "{sign}");
    }

    #[test]
    fn the_key_of_the_game_is_taken_only_if_it_is_there_with_its_password() {
        let folder = tempfile::tempdir().unwrap();
        let [store, password, lost] = ["game.jks", "password.txt", "lost"].map(|name| folder.path().join(name));
        for file in [&store, &password] {
            std::fs::write(file, "x").unwrap();
        }
        let named = |key: Option<&PathBuf>, secret: Option<&PathBuf>| {
            Key::named(|name| if name == KEY { key.cloned() } else { secret.cloned() })
        };
        assert!(
            named(None, None).unwrap().is_none(),
            "whoever names no key gets the one for trials"
        );
        let key = named(Some(&store), Some(&password)).unwrap().unwrap();
        assert_eq!((&key.store, key.password_file.as_ref()), (&store, Some(&password)));
        for (key, secret) in [
            (Some(&store), None),
            (None, Some(&password)),
            (Some(&lost), Some(&password)),
            (Some(&store), Some(&lost)),
        ] {
            assert!(named(key, secret).is_err(), "{key:?} with {secret:?}");
        }
    }

    #[test]
    fn a_newer_version_has_a_higher_number() {
        assert_eq!(code("0.1.0"), "100");
        assert_eq!(code("1.2.3"), "10203");
    }

    /// Whatever the system reads in the description fits to what is built.
    #[test]
    fn the_description_names_the_library_and_the_oldest_system_and_asks_for_nothing() {
        let description = include_str!("../package/android/AndroidManifest.xml");
        let library = LIBRARY.trim_start_matches("lib").trim_end_matches(".so");
        assert!(description.contains(&format!("android:value=\"{library}\"")));
        assert!(description.contains(&format!("android:minSdkVersion=\"{OLDEST}\"")));
        // The platform that packs the app knows the system for which it is made, and there the way back has to stay a key.
        assert!(description.contains(&format!("android:targetSdkVersion=\"{}\"", PLATFORM.3)));
        assert!(description.contains("android:enableOnBackInvokedCallback=\"false\""));
        assert!(!description.contains("uses-permission"));
        // Without them a wallpaper with other colours ended the game.
        assert!(description.contains("android:configChanges=\"assetsPaths|"));
        assert!(!description.contains("debuggable"));
        let manifest = include_str!("../../bins/thespade-android/Cargo.toml");
        assert!(manifest.contains(&format!("name = \"{PACKAGE}\"")));
        assert_eq!(PACKAGE.replace('-', "_"), library);
    }

    /// Every system finds a look of its own, and on each of them the picture has to fill the screen, around the hole for the camera.
    #[test]
    fn the_window_goes_around_the_hole_for_the_camera_on_every_system() {
        let looks = [
            include_str!("../package/android/res/values/values.xml"),
            include_str!("../package/android/res/values-v31/values.xml"),
        ];
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("package/android/res");
        let folders = std::fs::read_dir(folder).unwrap().flatten();
        let own = folders.filter(|folder| folder.path().join("values.xml").exists());
        assert_eq!(own.count(), looks.len(), "nobody looks at one of them");
        for look in looks {
            assert!(look.contains("<style name=\"Game\""), "{look}");
            assert!(
                look.contains("<item name=\"android:windowLayoutInDisplayCutoutMode\">shortEdges</item>"),
                "{look}"
            );
        }
    }

    #[test]
    fn the_app_holds_the_assets_and_names_nobody() {
        let folder = tempfile::tempdir().unwrap();
        let (root, stage) = (folder.path().join("project"), folder.path().join("stage"));
        let home = std::env::home_dir().unwrap();
        let source = format!("{}/.cargo/registry/engine.rs", home.display());
        for (file, content) in [
            ("LICENSE-NOTICE.md", "ours"),
            ("assets/characters/ambra.glb", "Ambra"),
            ("assets/vendor/raw.zip", "raw"),
            ("target/library.so", source.as_str()),
        ] {
            let file = root.join(file);
            files::create_folder(file.parent().unwrap()).unwrap();
            files::write(&file, content).unwrap();
        }
        files::create_folder(&stage.join("old")).unwrap();
        fill(&root, &root.join("target/library.so"), &stage, PHONE.1).unwrap();
        for file in [
            "lib/arm64-v8a/libthespade_android.so",
            "assets/characters/ambra.glb",
            "assets/licenze/thespade.md",
        ] {
            assert!(stage.join(file).exists(), "{file} is missing");
        }
        assert!(!stage.join("assets/vendor").exists() && !stage.join("old").exists());
        assert!(anonymous::whatever_names(&stage, &root).unwrap().is_empty());
        files::write(&stage.join("assets/note.txt"), format!("made in {}", root.display())).unwrap();
        assert_eq!(
            anonymous::whatever_names(&stage, &root).unwrap(),
            [PathBuf::from("assets/note.txt")]
        );
    }

    /// With the real tools and a small library, where they are installed. The bundle needs one more, which `BUNDLETOOL` has to name.
    #[test]
    fn an_app_comes_out_that_a_phone_would_take_and_a_bundle_for_google() {
        let tools = match Tools::find(PHONE) {
            Ok(tools) => tools,
            Err(missing) => return eprintln!("SKIPPED, {missing:#}"),
        };
        let folder = tempfile::tempdir().unwrap();
        let [stage, app, store] = ["stage", "game.apk", "key"].map(|name| folder.path().join(name));
        files::create_folder(&stage.join(PHONE.1)).unwrap();
        files::create_folder(&stage.join("assets/data")).unwrap();
        files::write(&stage.join(PHONE.1).join(LIBRARY), [0; 100]).unwrap();
        files::write(&stage.join("assets/data/hero.ron"), "()").unwrap();
        proc::capture(&mut new_key(&store)).unwrap();
        // The same password as that of the key for trials, but out of a file, as for the key of the game.
        let password_file = folder.path().join("password.txt");
        files::write(&password_file, "android\n").unwrap();
        let key = Key {
            store,
            alias: FOR_TRIALS,
            password_file: Some(password_file),
        };
        for mut step in tools.pack(&proc::root(), &stage, false, &key, &app) {
            proc::capture(&mut step).unwrap();
        }
        let list = proc::capture(
            Command::new(tools.build_tools.join(tool("aapt2")))
                .args(["dump", "badging"])
                .arg(&app),
        );
        let list = String::from_utf8(list.unwrap().stdout).unwrap();
        let name = format!(
            "package: name='thespade.adventures' versionCode='{}'",
            code(env!("CARGO_PKG_VERSION"))
        );
        for word in [&name, "native-code: 'arm64-v8a'", "minSdkVersion:'28'"] {
            assert!(list.contains(word), "{word}: {list}");
        }
        assert!(
            !list.contains("uses-permission") && !list.contains("application-debuggable"),
            "{list}"
        );
        let bundletool = match bundletool() {
            Ok(bundletool) => bundletool,
            Err(missing) => return eprintln!("NO BUNDLE, {missing:#}"),
        };
        let bundle = folder.path().join("game.aab");
        let name = "thespade.adventures.elsewhere";
        tools
            .bundle(&proc::root(), &stage, Some(name), &key, &bundletool, &bundle)
            .unwrap();
        let look = |what: &[&str]| {
            let mut dump = Command::new("java");
            dump.arg("-jar").arg(&bundletool).arg("dump").args(what);
            let dump = proc::capture(dump.arg(format!("--bundle={}", bundle.display()))).unwrap();
            String::from_utf8(dump.stdout).unwrap()
        };
        let number = look(&["manifest", "--xpath=/manifest/@android:versionCode"]);
        assert_eq!(number.trim(), code(env!("CARGO_PKG_VERSION")));
        assert_eq!(look(&["manifest", "--xpath=/manifest/@package"]).trim(), name);
        let activity = look(&["manifest", "--xpath=/manifest/application/activity/@android:name"]);
        assert_eq!(activity.trim(), "android.app.NativeActivity");
        let settings = look(&["config"]);
        for word in ["PAGE_ALIGNMENT_16K", "LANGUAGE"] {
            assert!(settings.contains(word), "{word}: {settings}");
        }
    }
}
