//! Project tooling: `cargo xtask <command>`. Plain Rust instead of shell scripts, so it works on Linux, macOS and
//! Windows alike (plan section 6.1).
//!
//! The next command is one more variant of [`Command`] with a module of its own. The next system to build for is one more
//! variant of `native::System`; the compiler then names every place that has to know about it.

mod android;
mod anonymous;
mod apple;
mod archive;
mod ci;
mod denylist;
mod deps;
mod dist;
mod e2e;
mod files;
mod guide;
mod ios;
mod ios_sign;
mod licences;
mod linux;
mod mac_store;
mod macos;
mod native;
mod notices;
mod platforms;
mod play;
mod proc;
mod screen;
mod site;
mod trial;
mod web;
mod windows;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "cargo xtask", about = "Tooling for TheSpade Adventures")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Play in the browser: build what is missing, start the server and open the game
    Play(play::Play),
    /// The same with what has been built already
    Serve(play::Serve),
    /// Play in a window: build the desktop program and start it
    Desktop,
    /// Make the package for players: dist/TheSpade-<system>/, with --archive also as one file
    Dist(dist::Args),
    /// Make the app for phones and tablets: dist/TheSpade-android.apk
    Android(android::Args),
    /// Make the app for iPhone and iPad, only on a Mac: dist/TheSpade-ios-unsigned.ipa
    Ios(ios::Args),
    /// Sign that app for the App Store and send it there, only on a Mac: dist/TheSpade-ios.ipa
    IosSign(ios_sign::Args),
    /// Make the app for the Mac App Store out of dist/TheSpade-macos/, only on a Mac: signed as dist/TheSpade-macos.pkg, or to try it
    MacStore(mac_store::Args),
    /// Run the quality gates G1 to G5 of plan section 7.1
    Ci(ci::Args),
    /// Check that the game compiles for Windows, macOS and iOS, and the server for the first two (G11)
    Platforms,
    /// Let a script play the game with real keys and pointer events (G6; needs Node)
    E2e(e2e::Args),
    /// Measure how fast the game loads and runs (G7). Only on a quiet computer on mains power
    Bench(e2e::Bench),
    /// Build the WebAssembly bundles (WebGL2 and WebGPU)
    BuildWeb(web::Args),
    /// One step of `build-web`
    #[command(hide = true)]
    Bind(web::Bind),
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Play(args) => play::play(&args),
        Command::Serve(args) => play::serve(&args),
        Command::Desktop => play::desktop(),
        Command::Dist(args) => dist::run(&args),
        Command::Android(args) => android::run(&args),
        Command::Ios(args) => ios::run(&args),
        Command::IosSign(args) => ios_sign::run(&args),
        Command::MacStore(args) => mac_store::run(&args),
        Command::Ci(args) => ci::run(&args),
        Command::Platforms => platforms::run(),
        Command::E2e(args) => e2e::run(&args),
        Command::Bench(args) => e2e::bench(&args),
        Command::BuildWeb(args) => web::run(&args),
        Command::Bind(args) => args.run(),
    }
}
