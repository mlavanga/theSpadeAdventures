//! Signs the app for iPhone and iPad for the App Store and sends it there: `dist/TheSpade-ios.ipa` out of the one that `cargo xtask ios` has
//! made. That takes a Mac, and a certificate, a profile and a key of a developer who is registered with Apple. Names of theirs stay out of every
//! output, because everybody can read what a run on GitHub has said.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::{files, ios, proc};

/// What Apple calls the app, for ever. It stands in the description of the app as well.
const NAME: &str = "thespade.adventures";
const SIGNED: &str = "TheSpade-ios.ipa";

#[derive(clap::Args)]
pub struct Args {
    /// The profile of the kind "App Store Connect" that the developer has made for thespade.adventures
    #[arg(long, value_name = "FILE.mobileprovision")]
    profile: PathBuf,
    /// Another app than dist/TheSpade-ios-unsigned.ipa
    #[arg(long)]
    app: Option<PathBuf>,
    /// Send it to App Store Connect as well. The variables APPLE_KEY_ID and APPLE_ISSUER_ID name the key, which lies in
    /// ~/.appstoreconnect/private_keys as AuthKey_<APPLE_KEY_ID>.p8
    #[arg(long)]
    send: bool,
}

pub fn run(args: &Args) -> Result<()> {
    ensure!(
        cfg!(target_os = "macos"),
        "this computer cannot sign the app for iPhone and iPad: that takes a Mac, or the workflow .github/workflows/ios.yml on GitHub \
         (plan/batons/4-app-store.md)"
    );
    // Whoever has forgotten it hears that before the work.
    let key = args.send.then(Key::of_this_computer).transpose()?;
    let ask = |words: &[&str], file: Option<&Path>| -> Result<String> {
        let answer = proc::capture(Command::new("security").args(words).args(file))?;
        Ok(String::from_utf8_lossy(&answer.stdout).into_owned())
    };
    let profile = ask(&["cms", "-D", "-i"], Some(&args.profile))?;
    let team = team_of(&profile)?;
    let certificates = ask(&["find-identity", "-v", "-p", "codesigning"], None)?;
    let certificate = certificate_of(&certificates, team).with_context(|| {
        format!("no certificate \"Apple Distribution\" of the team {team} with its key is in the keychain of this Mac")
    })?;

    let dist = proc::root().join("dist");
    let stage = dist.join("ios-store");
    files::remove_folder(&stage)?;
    files::create_folder(&stage)?;
    let unsigned = args.app.clone().unwrap_or_else(|| dist.join(ios::IPA));
    proc::capture(Command::new("unzip").arg("-q").arg(unsigned).arg("-d").arg(&stage))?;
    let app = stage.join("Payload").join(ios::APP);
    files::copy(&args.profile, &app.join("embedded.mobileprovision"))?;
    let rights = stage.join("rights.plist");
    files::write(&rights, rights_of(team))?;
    proc::capture(&mut sign(&app, &rights, certificate))?;
    proc::capture(Command::new("codesign").args(["--verify", "--strict"]).arg(&app))?;
    let ipa = dist.join(SIGNED);
    ios::pack(&stage, &ipa)?;
    files::remove_folder(&stage)?;
    println!("signed for the App Store: {}", ipa.display());

    if let Some(key) = key {
        proc::run(&mut send(&ipa, &key))?;
        println!(
            "handed to Apple. After some minutes it stands in App Store Connect under TestFlight, or a mail says why not"
        );
    }
    Ok(())
}

/// The key for App Store Connect. The secret part is a file that only Apple's tool opens.
struct Key {
    id: String,
    issuer: String,
}

impl Key {
    fn of_this_computer() -> Result<Self> {
        let [id, issuer] = ["APPLE_KEY_ID", "APPLE_ISSUER_ID"].map(|name| {
            let value = std::env::var(name).ok().filter(|value| !value.trim().is_empty());
            value.with_context(|| format!("{name} is not set (App Store Connect, Users and Access, Integrations)"))
        });
        Ok(Self {
            id: id?,
            issuer: issuer?,
        })
    }
}

/// The number of the team that has made a profile, if it is one for the store and for this app.
fn team_of(profile: &str) -> Result<&str> {
    let named = |key: &str| profile.split_once(&format!("<key>{key}</key>")).map(|(_, after)| after);
    let name = named("application-identifier")
        .and_then(|after| after.split_once("<string>")?.1.split_once("</string>"))
        .map(|(name, _)| name.trim());
    let (team, app) = name
        .and_then(|name| name.split_once('.'))
        .context("this is no profile for an app")?;
    ensure!(app == NAME, "this profile is for {app}, and the game is called {NAME}");
    let is_for_devices = named("ProvisionedDevices").or(named("ProvisionsAllDevices")).is_some();
    ensure!(
        !is_for_devices,
        "this profile is for devices that somebody has registered. The store wants one of the kind \"App Store Connect\""
    );
    Ok(team)
}

/// What Apple calls entitlements: the least that every app in the store has.
fn rights_of(team: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>application-identifier</key>
	<string>{team}.{NAME}</string>
	<key>com.apple.developer.team-identifier</key>
	<string>{team}</string>
	<key>beta-reports-active</key>
	<true/>
	<key>get-task-allow</key>
	<false/>
</dict>
</plist>
"#
    )
}

/// The certificate with which this team hands apps to the store, by its number: its name is that of a person or a company.
fn certificate_of<'a>(certificates: &'a str, team: &str) -> Option<&'a str> {
    let team = format!("({team})");
    let mut lines = certificates.lines();
    let line = lines.find(|line| line.contains("Distribution: ") && line.contains(&team))?;
    line.split_whitespace().nth(1)
}

fn sign(app: &Path, rights: &Path, certificate: &str) -> Command {
    let mut codesign = Command::new("codesign");
    codesign.args(["--force", "--sign", certificate, "--entitlements"]);
    codesign.arg(rights).arg(app);
    codesign
}

fn send(ipa: &Path, key: &Key) -> Command {
    let mut altool = Command::new("xcrun");
    altool
        .args(["altool", "--upload-app", "--type", "ios", "--file"])
        .arg(ipa);
    altool.args(["--apiKey", &key.id, "--apiIssuer", &key.issuer]);
    altool
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The part of a profile that counts, as `security cms -D` prints it.
    fn profile(app: &str, more: &str) -> String {
        format!(
            "<plist version=\"1.0\">\n<dict>\n\t<key>AppIDName</key>\n\t<string>The game</string>\n{more}\t<key>Entitlements</key>\n\t<dict>\n\
             \t\t<key>beta-reports-active</key>\n\t\t<true/>\n\t\t<key>application-identifier</key>\n\t\t<string>{app}</string>\n\
             \t\t<key>get-task-allow</key>\n\t\t<false/>\n\t</dict>\n\t<key>TeamName</key>\n\t<string>Somebody</string>\n</dict>\n</plist>\n"
        )
    }

    #[test]
    fn only_a_profile_for_the_store_and_for_this_app_is_taken() {
        let good = profile("ABCDE12345.thespade.adventures", "");
        assert_eq!(team_of(&good).unwrap(), "ABCDE12345");
        let devices = "\t<key>ProvisionedDevices</key>\n\t<array>\n\t\t<string>0000</string>\n\t</array>\n";
        for (wrong, word) in [
            (profile("ABCDE12345.*", ""), "is for *"),
            (profile("ABCDE12345.com.somebody.other", ""), "com.somebody.other"),
            (profile("ABCDE12345.thespade.adventures", devices), "registered"),
            ("no profile at all".into(), "no profile"),
        ] {
            let error = team_of(&wrong).unwrap_err().to_string();
            assert!(error.contains(word), "{error}");
        }
    }

    #[test]
    fn the_certificate_is_that_of_the_team_and_for_the_store() {
        let certificates = "  1) 1111 \"Apple Development: Somebody (ABCDE12345)\"\n  2) 2222 \"Apple Distribution: Another (ZZZZZ99999)\"\n  \
                            3) 3333 \"Apple Distribution: Somebody & Co. (ABCDE12345)\"\n     3 valid identities found\n";
        assert_eq!(certificate_of(certificates, "ABCDE12345"), Some("3333"));
        assert_eq!(certificate_of(certificates, "QQQQQ00000"), None);
        assert_eq!(certificate_of("     0 valid identities found\n", "ABCDE12345"), None);
    }

    #[test]
    fn the_rights_name_the_app_as_its_description_does() {
        assert!(include_str!("../package/ios/Info.plist").contains(&format!("<string>{NAME}</string>")));
        let rights = rights_of("ABCDE12345");
        assert!(
            rights.contains("<string>ABCDE12345.thespade.adventures</string>"),
            "{rights}"
        );
        // What Apple allows is what stands in the profile, and a profile for the store lets nobody look into the running app.
        assert_eq!(team_of(&rights).unwrap(), "ABCDE12345");
        assert!(rights.contains("<key>get-task-allow</key>\n\t<false/>"), "{rights}");
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn without_a_mac_it_says_so_in_one_sentence() {
        let args = Args {
            profile: "store.mobileprovision".into(),
            app: None,
            send: true,
        };
        let error = format!("{:#}", run(&args).unwrap_err());
        assert!(error.contains("a Mac") && !error.contains('\n'), "{error}");
    }

    /// Whatever the workflow calls exists under this name.
    #[test]
    fn the_workflow_hands_over_what_this_wants() {
        let workflow = include_str!("../../.github/workflows/ios.yml");
        for word in [
            "cargo xtask ios-sign --profile ",
            "--send",
            "APPLE_KEY_ID: ${{ secrets.APPLE_KEY_ID }}",
            "APPLE_ISSUER_ID: ${{ secrets.APPLE_ISSUER_ID }}",
        ] {
            assert!(workflow.contains(word), "{word}");
        }
    }
}
