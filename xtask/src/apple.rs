//! What the app for iPhone and iPad and the one for the Mac have in common: the words with which Xcode describes whatever it makes, and what it takes
//! to sign an app for the App Store and to send it there. Names of the developer stay out of every output, because everybody can read what a run on
//! GitHub has said.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, anyhow, ensure};

use crate::proc;

/// What Apple calls the app, for ever. It stands in the description of every app as well.
pub const NAME: &str = "thespade.adventures";

/// What the app knows about its player: nothing.
pub const PRIVACY: &str = include_str!("../package/ios/PrivacyInfo.xcprivacy");

/// What Xcode says about itself and about this Mac.
#[derive(Debug, Default, PartialEq)]
pub struct Xcode {
    /// Version and build of the libraries: `26.5` and `23F73`.
    pub sdk: [String; 2],
    /// The same for Xcode, as it writes them itself: `2660` and `17G5`.
    pub xcode: [String; 2],
    pub mac: String,
}

impl Xcode {
    /// `sdk` is what Xcode calls the libraries of a system: `iphoneos`, `macosx`. Without them there is nothing to describe.
    pub fn ask(sdk: &str) -> Result<Self> {
        let ask = |program: &str, words: &[&str]| -> Result<String> {
            let answer = proc::capture(Command::new(program).args(words))?;
            Ok(String::from_utf8_lossy(&answer.stdout).trim().to_owned())
        };
        let version = ask("xcrun", &["--sdk", sdk, "--show-sdk-version"])?;
        // These only stand in the description of the app.
        let build = ask("xcrun", &["--sdk", sdk, "--show-sdk-build-version"]).unwrap_or_default();
        let itself = ask("xcodebuild", &["-version"]).unwrap_or_default();
        Ok(Self {
            sdk: [version, build],
            xcode: numbers_of(&itself).unwrap_or_default(),
            mac: ask("sw_vers", &["-buildVersion"]).unwrap_or_default(),
        })
    }

    /// Writes into the description of an app with what it was made, as Xcode does with every app of its own. The store reads it.
    pub fn describe(&self, info: &str) -> String {
        let [sdk_version, sdk_build] = &self.sdk;
        let [xcode, xcode_build] = &self.xcode;
        let mut info = info.to_owned();
        for (name, value) in [
            ("{sdk-version}", sdk_version),
            ("{sdk-build}", sdk_build),
            ("{xcode}", xcode),
            ("{xcode-build}", xcode_build),
            ("{mac}", &self.mac),
        ] {
            info = info.replace(name, value);
        }
        info
    }
}

/// The answer to `xcodebuild -version` are two lines, `Xcode 26.6` and `Build version 17G5`. An app calls them `2660` and `17G5`.
fn numbers_of(answer: &str) -> Option<[String; 2]> {
    let (version, build) = answer.split_once('\n')?;
    let mut numbers = version.strip_prefix("Xcode ")?.trim().split('.');
    let mut next = || numbers.next().unwrap_or("0");
    let version = format!("{:0>2}{}{}", next(), next(), next());
    Some([version, build.trim().strip_prefix("Build version ")?.to_owned()])
}

/// The key for App Store Connect. The secret part is a file that only Apple's tool opens.
pub struct Key {
    id: String,
    issuer: String,
}

impl Key {
    /// The variables APPLE_KEY_ID and APPLE_ISSUER_ID name it.
    pub fn of_this_computer() -> Result<Self> {
        let [id, issuer] = ["APPLE_KEY_ID", "APPLE_ISSUER_ID"].map(|name| {
            let value = std::env::var(name).ok().filter(|value| !value.trim().is_empty());
            value.with_context(|| format!("{name} is not set (App Store Connect, Users and Access, Integrations)"))
        });
        Ok(Self {
            id: id?,
            issuer: issuer?,
        })
    }

    /// Hands a signed app to Apple.
    pub fn send(&self, app: &Path) -> Command {
        let mut altool = Command::new("xcrun");
        altool.args(["altool", "--upload-package"]).arg(app);
        altool.args(["--api-key", &self.id, "--api-issuer", &self.issuer]);
        altool
    }
}

/// What stands in a profile that the developer has made for the app.
pub fn read_profile(profile: &Path) -> Result<String> {
    let answer = proc::capture(Command::new("security").args(["cms", "-D", "-i"]).arg(profile))?;
    Ok(String::from_utf8_lossy(&answer.stdout).into_owned())
}

/// The number of the team that has made a profile, if it is one for the store and for this app.
pub fn team_of(profile: &str) -> Result<&str> {
    let named = |key: &str| profile.split_once(&format!("<key>{key}</key>")).map(|(_, after)| after);
    // The second one is how a Mac calls it.
    let name = named("application-identifier")
        .or(named("com.apple.application-identifier"))
        .and_then(|after| after.split_once("<string>")?.1.split_once("</string>"))
        .map(|(name, _)| name.trim());
    let (team, app) = name
        .and_then(|name| name.split_once('.'))
        .context("this is no profile for an app")?;
    ensure!(app == NAME, "this profile is for {app}, and the game is called {NAME}");
    let is_for_devices = named("ProvisionedDevices").or(named("ProvisionsAllDevices")).is_some();
    ensure!(
        !is_for_devices,
        "this profile is not for the store, but for devices that somebody has registered or for apps that go around it. The store wants one of the \
         kind \"App Store Connect\""
    );
    Ok(team)
}

/// A certificate with its key in the keychain of this Mac.
#[derive(Debug, PartialEq, Eq)]
pub struct Certificate {
    number: String,
    /// That of a person or a company.
    name: String,
}

impl Certificate {
    /// The one of this kind that belongs to the team.
    pub fn find(kind: &str, team: &str) -> Result<Self> {
        let answer = proc::capture(Command::new("security").args(["find-identity", "-v"]))?;
        Self::among(&String::from_utf8_lossy(&answer.stdout), kind, team).with_context(|| {
            format!("no certificate \"{kind}\" of the team {team} with its key is in the keychain of this Mac")
        })
    }

    fn among(list: &str, kind: &str, team: &str) -> Option<Self> {
        let mut entries = list.lines().filter_map(|line| {
            let (number, name) = line.split_once('"')?;
            let number = number.split_whitespace().nth(1)?;
            Some((number, name.strip_suffix('"')?))
        });
        let (number, name) =
            entries.find(|(_, name)| name.starts_with(&format!("{kind}: ")) && name.ends_with(&format!("({team})")))?;
        Some(Self {
            number: number.to_owned(),
            name: name.to_owned(),
        })
    }

    pub fn number(&self) -> &str {
        &self.number
    }

    /// Lets one of Apple's tools work with the certificate. If it fails it may call the certificate by its name, and that stays here.
    pub fn run(&self, tool: &mut Command) -> Result<()> {
        let done = proc::capture(tool).map(drop);
        done.map_err(|error| anyhow!(format!("{error:#}").replace(&self.name, "(the certificate)")))
    }
}

/// Signs an app with the rights that it needs. `certificate` is the number of one, or `-` for a signature that names nobody.
pub fn sign(app: &Path, rights: &Path, certificate: &str) -> Command {
    let mut codesign = Command::new("codesign");
    codesign.args(["--force", "--sign", certificate, "--entitlements"]);
    codesign.arg(rights).arg(app);
    codesign
}

/// What Apple calls entitlements. `codesign` takes no comments in that file.
pub fn rights(entries: &[(&str, Right)]) -> String {
    let entries: String = entries
        .iter()
        .map(|(key, right)| {
            let value = match right {
                Right::Yes => "<true/>".to_owned(),
                Right::No => "<false/>".to_owned(),
                Right::Named(name) => format!("<string>{name}</string>"),
            };
            format!("\t<key>{key}</key>\n\t{value}\n")
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n{entries}</dict>\n</plist>\n"
    )
}

pub enum Right {
    Yes,
    No,
    Named(String),
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// The part of a profile that counts, as `security cms -D` prints it.
    fn profile(key: &str, app: &str, more: &str) -> String {
        format!(
            "<plist version=\"1.0\">\n<dict>\n\t<key>AppIDName</key>\n\t<string>The game</string>\n{more}\t<key>Entitlements</key>\n\t<dict>\n\
             \t\t<key>beta-reports-active</key>\n\t\t<true/>\n\t\t<key>{key}</key>\n\t\t<string>{app}</string>\n\
             \t\t<key>get-task-allow</key>\n\t\t<false/>\n\t</dict>\n\t<key>TeamName</key>\n\t<string>Somebody</string>\n</dict>\n</plist>\n"
        )
    }

    #[test]
    fn only_a_profile_for_the_store_and_for_this_app_is_taken() {
        const PHONE: &str = "application-identifier";
        for key in [PHONE, "com.apple.application-identifier"] {
            assert_eq!(
                team_of(&profile(key, "ABCDE12345.thespade.adventures", "")).unwrap(),
                "ABCDE12345"
            );
        }
        let devices = "\t<key>ProvisionedDevices</key>\n\t<array>\n\t\t<string>0000</string>\n\t</array>\n";
        let outside = "\t<key>ProvisionsAllDevices</key>\n\t<true/>\n";
        for (wrong, word) in [
            (profile(PHONE, "ABCDE12345.*", ""), "is for *"),
            (
                profile(PHONE, "ABCDE12345.com.somebody.other", ""),
                "com.somebody.other",
            ),
            (profile(PHONE, "ABCDE12345.thespade.adventures", devices), "registered"),
            (
                profile(PHONE, "ABCDE12345.thespade.adventures", outside),
                "go around it",
            ),
            ("no profile at all".into(), "no profile"),
        ] {
            let error = team_of(&wrong).unwrap_err().to_string();
            assert!(error.contains(word), "{error}");
        }
    }

    #[test]
    fn the_certificate_is_that_of_the_team_and_for_this_purpose() {
        let list = "  1) 1111 \"Apple Development: Somebody (ABCDE12345)\"\n  2) 2222 \"Apple Distribution: Another (ZZZZZ99999)\"\n  \
                    3) 3333 \"Apple Distribution: Somebody & Co. (ABCDE12345)\"\n  \
                    4) 4444 \"3rd Party Mac Developer Installer: Somebody & Co. (ABCDE12345)\"\n     4 valid identities found\n";
        let number = |kind, team| Certificate::among(list, kind, team).map(|found| found.number);
        assert_eq!(number("Apple Distribution", "ABCDE12345").as_deref(), Some("3333"));
        assert_eq!(
            number("3rd Party Mac Developer Installer", "ABCDE12345").as_deref(),
            Some("4444")
        );
        assert_eq!(number("3rd Party Mac Developer Installer", "ZZZZZ99999"), None);
        assert_eq!(number("Apple Distribution", "QQQQQ00000"), None);
        assert_eq!(
            Certificate::among("     0 valid identities found\n", "Apple Distribution", "ABCDE12345"),
            None
        );
    }

    /// Everybody can read what a run on GitHub has said.
    #[cfg(unix)]
    #[test]
    fn a_tool_that_fails_does_not_tell_whose_certificate_it_is() {
        let certificate = Certificate {
            number: "3333".into(),
            name: "Apple Distribution: Somebody & Co. (ABCDE12345)".into(),
        };
        let mut tool = Command::new("sh");
        tool.args(["-c", "echo \"no key for $1\" >&2; exit 1", "tool", &certificate.name]);
        let error = format!("{:#}", certificate.run(&mut tool).unwrap_err());
        assert!(
            error.contains("no key for (the certificate)") && !error.contains("Somebody"),
            "{error}"
        );
        certificate.run(&mut Command::new("true")).unwrap();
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
    fn an_app_goes_to_apple_with_the_key_that_the_computer_names() {
        let key = Key {
            id: "K1".into(),
            issuer: "I1".into(),
        };
        assert_eq!(
            words(&key.send(Path::new("game.pkg"))),
            "xcrun altool --upload-package game.pkg --api-key K1 --api-issuer I1"
        );
        assert_eq!(
            words(&sign(Path::new("game.app"), Path::new("rights.plist"), "-")),
            "codesign --force --sign - --entitlements rights.plist game.app"
        );
    }

    /// With the strokes that a Mac puts between folders: these tests also run on Windows, the commands never do.
    pub fn words(command: &Command) -> String {
        let program = command.get_program().to_string_lossy().into_owned();
        let words = command.get_args().map(|word| word.to_string_lossy().into_owned());
        let words = std::iter::once(program).chain(words).collect::<Vec<_>>().join(" ");
        words.replace(std::path::MAIN_SEPARATOR, "/")
    }

    /// What Xcode 26.6 has said on a Mac.
    pub fn xcode() -> Xcode {
        Xcode {
            sdk: ["26.5", "23F73"].map(String::from),
            xcode: ["2660", "17G5"].map(String::from),
            mac: "25G80".into(),
        }
    }

    /// What stands behind a key in one of Apple's files.
    pub fn value<'a>(file: &'a str, key: &str) -> &'a str {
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
}
