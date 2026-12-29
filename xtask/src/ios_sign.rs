//! Signs the app for iPhone and iPad for the App Store and sends it there: `dist/TheSpade-ios.ipa` out of the one that `cargo xtask ios` has
//! made. That takes a Mac, and a certificate, a profile and a key of a developer who is registered with Apple.

use std::path::PathBuf;
use std::process::Command;

use anyhow::{Result, ensure};

use crate::apple::{self, Certificate, Key, NAME, Right};
use crate::{files, ios, proc};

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
    let profile = apple::read_profile(&args.profile)?;
    let team = apple::team_of(&profile)?;
    let certificate = Certificate::find("Apple Distribution", team)?;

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
    certificate.run(&mut apple::sign(&app, &rights, certificate.number()))?;
    certificate.run(Command::new("codesign").args(["--verify", "--strict"]).arg(&app))?;
    let ipa = dist.join(SIGNED);
    ios::pack(&stage, &ipa)?;
    files::remove_folder(&stage)?;
    println!("signed for the App Store: {}", ipa.display());

    if let Some(key) = key {
        proc::run(&mut key.send(&ipa))?;
        println!(
            "handed to Apple. After some minutes it stands in App Store Connect under TestFlight, or a mail says why not"
        );
    }
    Ok(())
}

/// The least that every app in the store has.
fn rights_of(team: &str) -> String {
    apple::rights(&[
        ("application-identifier", Right::Named(format!("{team}.{NAME}"))),
        ("com.apple.developer.team-identifier", Right::Named(team.to_owned())),
        ("beta-reports-active", Right::Yes),
        ("get-task-allow", Right::No),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rights_name_the_app_as_its_description_does() {
        assert!(include_str!("../package/ios/Info.plist").contains(&format!("<string>{NAME}</string>")));
        let rights = rights_of("ABCDE12345");
        assert!(
            rights.contains("<string>ABCDE12345.thespade.adventures</string>"),
            "{rights}"
        );
        // What Apple allows is what stands in the profile, and a profile for the store lets nobody look into the running app.
        assert_eq!(apple::team_of(&rights).unwrap(), "ABCDE12345");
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
