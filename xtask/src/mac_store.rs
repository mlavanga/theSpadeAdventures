//! Makes the app for the Mac App Store out of the package for macOS that `cargo xtask dist` has made and somebody has tried: the same program in the same
//! folder, without the server and the website beside it. The store wants it to live in a sandbox, where it sees nothing but its own files and what the
//! rights below allow. With a profile and the certificates of a developer who is registered with Apple it becomes `dist/TheSpade-macos.pkg`; without
//! them it is an app that starts on this Mac, to find out how the game gets along in there.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::apple::{self, Certificate, Key, NAME, PRIVACY, Right};
use crate::dist::{APP, LICENCES};
use crate::native::GAME;
use crate::{files, macos, proc};

const SIGNED: &str = "TheSpade-macos.pkg";
/// Does the same as this command, for a developer who has a Mac and neither Rust nor the repository.
const SCRIPT: &str = include_str!("../package/mac-store/sign.sh");

#[derive(clap::Args)]
pub struct Args {
    /// The package that it is made of
    #[arg(long, value_name = "FOLDER", default_value = "dist/TheSpade-macos")]
    package: PathBuf,
    /// The number of this upload. Apple takes each only once for a version, and only a higher one than before. Without it: the version
    #[arg(long)]
    number: Option<u32>,
    /// The profile of the kind "Mac App Store Connect" that the developer has made for thespade.adventures. Without it nobody signs the app
    #[arg(long, value_name = "FILE.provisionprofile")]
    profile: Option<PathBuf>,
    /// Send it to App Store Connect as well. The variables APPLE_KEY_ID and APPLE_ISSUER_ID name the key, which lies in
    /// ~/.appstoreconnect/private_keys as AuthKey_<APPLE_KEY_ID>.p8
    #[arg(long, requires = "profile")]
    send: bool,
}

pub fn run(args: &Args) -> Result<()> {
    ensure!(
        cfg!(target_os = "macos"),
        "this computer cannot make the app for the Mac App Store: that takes a Mac, or the workflow .github/workflows/mac-store.yml on GitHub \
         (plan/batons/4-app-store.md)"
    );
    // Whoever has forgotten something hears that before the work.
    let key = args.send.then(Key::of_this_computer).transpose()?;
    let signer = args.profile.as_deref().map(Signer::with).transpose()?;

    let root = proc::root();
    let (dist, stage) = (root.join("dist"), root.join("dist").join("mac-store"));
    files::remove_folder(&stage)?;
    let app = stage.join(APP);
    fill(&root.join(&args.package), &app, args.number)?;
    macos::check(&app.join("Contents").join("MacOS").join(GAME))?;
    proc::capture(&mut check(&app))?;
    let rights = stage.join("rights.plist");
    files::write(&rights, rights_of(signer.as_ref().map(|signer| signer.team.as_str())))?;

    if let Some(signer) = &signer {
        files::copy(&signer.profile, &app.join("Contents").join("embedded.provisionprofile"))?;
    }
    proc::capture(&mut unmark(&app))?;

    let Some(Signer {
        app: of_app, installer, ..
    }) = &signer
    else {
        proc::capture(&mut apple::sign(&app, &rights, "-"))?;
        proc::capture(&mut verify(&app))?;
        files::write(&stage.join("sign.sh"), SCRIPT)?;
        println!("ready to be tried, no store takes it yet: {}", app.display());
        return Ok(());
    };
    of_app.run(&mut apple::sign(&app, &rights, of_app.number()))?;
    of_app.run(&mut verify(&app))?;
    let package = dist.join(SIGNED);
    installer.run(&mut pack(&app, installer.number(), &package))?;
    println!("signed for the Mac App Store: {}", package.display());

    if let Some(key) = key {
        proc::run(&mut key.send(&package))?;
        println!(
            "handed to Apple. After some minutes it stands in App Store Connect among the builds, or a mail says why not"
        );
    }
    Ok(())
}

/// Who signs, and with what.
struct Signer {
    profile: PathBuf,
    team: String,
    /// The Mac App Store wants two certificates: one for the app, one for the package in which it travels.
    app: Certificate,
    installer: Certificate,
}

impl Signer {
    fn with(profile: &Path) -> Result<Self> {
        let content = apple::read_profile(profile)?;
        let team = apple::team_of(&content)?;
        Ok(Self {
            profile: profile.to_owned(),
            team: team.to_owned(),
            app: Certificate::find("Apple Distribution", team)?,
            // That is how a keychain calls the certificate "Mac Installer Distribution".
            installer: Certificate::find("3rd Party Mac Developer Installer", team)?,
        })
    }
}

/// Puts the app together. What lies beside it in the package and belongs to the game comes into it: the licences. The short cut to the assets stays
/// behind, because nothing but programs may lie among the programs, and so does the signature of the package.
fn fill(package: &Path, app: &Path, number: Option<u32>) -> Result<()> {
    let (from, to) = (package.join(APP).join("Contents"), app.join("Contents"));
    files::create_folder(&to.join("MacOS"))?;
    files::copy(&from.join("MacOS").join(GAME), &to.join("MacOS").join(GAME))?;
    let resources = to.join("Resources");
    files::copy_folder(&from.join("Resources"), &resources, &[])?;
    files::copy_folder(&package.join(LICENCES), &resources.join("assets").join(LICENCES), &[])?;
    files::write(&resources.join("PrivacyInfo.xcprivacy"), PRIVACY)?;
    let info = from.join("Info.plist");
    let info = std::fs::read_to_string(&info).with_context(|| info.display().to_string())?;
    let info = match number {
        Some(number) => numbered(&info, number).context("the description of the app has no number")?,
        None => info,
    };
    files::write(&to.join("Info.plist"), info)
}

/// The same description with another `CFBundleVersion`.
fn numbered(info: &str, number: u32) -> Option<String> {
    let (before, after) = info.split_once("<key>CFBundleVersion</key>")?;
    let (gap, after) = after.split_once("<string>")?;
    let (_, after) = after.split_once("</string>")?;
    Some(format!(
        "{before}<key>CFBundleVersion</key>{gap}<string>{number}</string>{after}"
    ))
}

/// What the game may do in its sandbox. To draw, to play sounds and to write into its own folder is allowed to all, and it needs nothing else: neither
/// the internet nor the files of the player, nor USB or Bluetooth for game controllers, because it reads none (`ts_input`). Apple asks what every
/// further right is for. With a team it says to whom the app belongs, as the profile does.
fn rights_of(team: Option<&str>) -> String {
    let mut rights = vec![("com.apple.security.app-sandbox", Right::Yes)];
    if let Some(team) = team {
        rights.push((
            "com.apple.application-identifier",
            Right::Named(format!("{team}.{NAME}")),
        ));
        rights.push(("com.apple.developer.team-identifier", Right::Named(team.to_owned())));
    }
    apple::rights(&rights)
}

/// Whether macOS can read what the app says about itself.
fn check(app: &Path) -> Command {
    let mut plutil = Command::new("plutil");
    plutil.arg("-lint").arg(app.join("Contents").join("Info.plist"));
    plutil.arg(app.join("Contents").join("Resources").join("PrivacyInfo.xcprivacy"));
    plutil
}

/// Files from the internet carry a mark on a Mac, and their copies do as well. Apple sends back a package in which any file has it, the profile for
/// example (ITMS-91109, <https://developer.apple.com/forums/thread/770778>).
fn unmark(app: &Path) -> Command {
    let mut xattr = Command::new("xattr");
    xattr.arg("-cr").arg(app);
    xattr
}

fn verify(app: &Path) -> Command {
    let mut codesign = Command::new("codesign");
    codesign.args(["--verify", "--strict"]).arg(app);
    codesign
}

/// The package in which an app travels to the store. It says that the app belongs into the folder of all programs.
fn pack(app: &Path, certificate: &str, package: &Path) -> Command {
    let mut productbuild = Command::new("productbuild");
    productbuild.args(["--sign", certificate, "--component"]).arg(app);
    productbuild.arg("/Applications").arg(package);
    productbuild
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apple::tests::{value, words};

    /// A package as `cargo xtask dist` leaves it on a Mac.
    fn package(root: &Path) -> PathBuf {
        let package = root.join("TheSpade-macos");
        for (file, content) in [
            (
                "TheSpade Adventures.app/Contents/Info.plist",
                include_str!("../package/Info.plist"),
            ),
            ("TheSpade Adventures.app/Contents/MacOS/thespade", "the game"),
            ("TheSpade Adventures.app/Contents/Resources/icon.icns", "icon"),
            (
                "TheSpade Adventures.app/Contents/Resources/assets/data/hero.ron",
                "hero",
            ),
            ("TheSpade Adventures.app/Contents/_CodeSignature/CodeResources", "old"),
            ("licenze/librerie.txt", "libraries"),
            ("licenze/thespade.md", "ours"),
            ("thespade-server", "the server"),
            ("web/index.html", "page"),
        ] {
            let file = package.join(file);
            files::create_folder(file.parent().unwrap()).unwrap();
            files::write(&file, content).unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink("../Resources/assets", package.join(APP).join("Contents/MacOS/assets")).unwrap();
        package
    }

    #[test]
    fn the_app_holds_the_game_with_its_licences_and_nothing_else() {
        let root = tempfile::tempdir().unwrap();
        let app = root.path().join("stage").join(APP);
        fill(&package(root.path()), &app, Some(7)).unwrap();
        let entries = walkdir::WalkDir::new(&app)
            .sort_by_file_name()
            .into_iter()
            .map(Result::unwrap);
        let files = entries.filter(|entry| !entry.file_type().is_dir());
        let files: Vec<_> = files
            .map(|file| {
                file.path()
                    .strip_prefix(&app)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        assert_eq!(
            files,
            [
                "Contents/Info.plist",
                "Contents/MacOS/thespade",
                "Contents/Resources/PrivacyInfo.xcprivacy",
                "Contents/Resources/assets/data/hero.ron",
                "Contents/Resources/assets/licenze/librerie.txt",
                "Contents/Resources/assets/licenze/thespade.md",
                "Contents/Resources/icon.icns",
            ]
        );
        let info = std::fs::read_to_string(app.join("Contents/Info.plist")).unwrap();
        assert_eq!(value(&info, "CFBundleVersion"), "7");
        assert_eq!(value(&info, "CFBundleShortVersionString"), "{version}");
        assert_eq!(value(&info, "CFBundleIdentifier"), NAME);
    }

    #[test]
    fn the_game_asks_its_sandbox_for_nothing() {
        let trial = rights_of(None);
        assert_eq!(value(&trial, "com.apple.security.app-sandbox"), "<true/>");
        assert_eq!(trial.matches("<key>").count(), 1, "{trial}");
        let store = rights_of(Some("ABCDE12345"));
        assert_eq!(
            value(&store, "com.apple.application-identifier"),
            "ABCDE12345.thespade.adventures"
        );
        assert_eq!(value(&store, "com.apple.developer.team-identifier"), "ABCDE12345");
        // What a profile for this app says as well.
        assert_eq!(apple::team_of(&store).unwrap(), "ABCDE12345");
        // `codesign` refuses a file with comments.
        assert!(!store.contains("<!--") && !store.contains('\r'));
    }

    #[test]
    fn the_package_puts_the_app_where_all_programs_are() {
        let call = pack(Path::new("stage/game.app"), "4444", Path::new("dist/game.pkg"));
        assert_eq!(
            words(&call),
            "productbuild --sign 4444 --component stage/game.app /Applications dist/game.pkg"
        );
    }

    /// The script calls the same tools with the same words. They are stand-ins here that only write down how they were called.
    #[cfg(unix)]
    #[test]
    fn the_script_for_the_developer_does_the_same() {
        use std::os::unix::fs::PermissionsExt;

        let root = tempfile::tempdir().unwrap();
        let (tools, stage) = (root.path().join("tools"), root.path().join("stage"));
        files::create_folder(&tools).unwrap();
        files::create_folder(&stage.join(APP).join("Contents")).unwrap();
        files::write(&stage.join("sign.sh"), SCRIPT).unwrap();
        let tool = |name: &str, answer: &str| {
            let tool = tools.join(name);
            files::write(&tool, format!("#!/bin/sh\n{answer}\n")).unwrap();
            std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        // `security` prints the profile as it is, and two certificates of each kind.
        tool(
            "security",
            "[ \"$1\" = cms ] && exec cat \"$4\"\ncat <<END\n  1) 1111 \"Apple Distribution: Another (ZZZZZ99999)\"\n  \
             2) 3333 \"Apple Distribution: Somebody & Co. (ABCDE12345)\"\n  3) 4444 \"3rd Party Mac Developer Installer: Somebody & Co. (ABCDE12345)\"\n\
             \x20    3 valid identities found\nEND",
        );
        for name in ["xattr", "codesign", "productbuild"] {
            tool(name, &format!("echo \"{name} $*\" >> \"$CALLS\""));
        }
        let (profile, calls) = (root.path().join("my store.provisionprofile"), root.path().join("calls"));
        let sign = |content: &str| {
            files::write(&profile, content).unwrap();
            let path = std::env::join_paths(
                std::iter::once(tools.clone()).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
            );
            let mut bash = Command::new("bash");
            bash.arg(stage.join("sign.sh")).arg(&profile);
            bash.env("PATH", path.unwrap()).env("CALLS", &calls).output().unwrap()
        };

        let good = rights_of(Some("ABCDE12345"));
        let done = sign(&good);
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        let (app, rights) = (stage.join(APP), stage.join("rights.plist"));
        let wanted = [
            unmark(&app),
            apple::sign(&app, &rights, "3333"),
            verify(&app),
            pack(&app, "4444", &stage.join(SIGNED)),
        ];
        let called = std::fs::read_to_string(&calls).unwrap();
        assert_eq!(called.lines().collect::<Vec<_>>(), wanted.each_ref().map(words));
        assert_eq!(std::fs::read_to_string(&rights).unwrap(), good);
        assert_eq!(
            std::fs::read_to_string(app.join("Contents/embedded.provisionprofile")).unwrap(),
            good
        );

        // Whatever does not fit is said before anything is touched.
        std::fs::remove_file(&calls).unwrap();
        let devices = "<key>ProvisionedDevices</key>\n<array/>\n</dict>";
        for (wrong, word) in [
            (
                good.replace("ABCDE12345.thespade.adventures", "ABCDE12345.com.somebody.other"),
                "com.somebody.other",
            ),
            (good.replace("</dict>", devices), "not for the store"),
            (rights_of(Some("ZZZZZ99999")), "Mac Installer Distribution"),
            (rights_of(Some("QQQQQ00000")), "Apple Distribution"),
            ("no profile at all".to_owned(), "no app"),
        ] {
            let refused = sign(&wrong);
            let error = String::from_utf8_lossy(&refused.stderr).into_owned();
            assert!(!refused.status.success() && error.contains(word), "{word}: {error}");
        }
        assert!(!calls.exists());
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn without_a_mac_it_says_so_in_one_sentence() {
        let args = Args {
            package: "dist/TheSpade-macos".into(),
            number: None,
            profile: None,
            send: false,
        };
        let error = format!("{:#}", run(&args).unwrap_err());
        assert!(error.contains("a Mac") && !error.contains('\n'), "{error}");
    }

    /// Whatever the workflow calls exists under this name.
    #[test]
    fn the_workflow_hands_over_what_this_wants() {
        let workflow = include_str!("../../.github/workflows/mac-store.yml");
        for word in [
            "cargo xtask mac-store --package ",
            "--number ${{ github.run_number }}",
            "--profile ",
            "--send",
            "APPLE_KEY_ID: ${{ secrets.APPLE_KEY_ID }}",
            "APPLE_ISSUER_ID: ${{ secrets.APPLE_ISSUER_ID }}",
        ] {
            assert!(workflow.contains(word), "{word}");
        }
    }
}
