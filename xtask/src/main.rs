//! Project tooling: `cargo xtask <command>`. Plain Rust instead of shell scripts, so it works on Linux, macOS and
//! Windows alike (plan section 6.1).

mod ci;
mod denylist;
mod deps;
mod proc;
mod web;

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
    /// Run the quality gates G1 to G5 of plan section 7.1
    Ci(ci::Args),
    /// Build the WebAssembly bundles (WebGL2 and WebGPU)
    BuildWeb(web::Args),
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Ci(args) => ci::run(&args),
        Command::BuildWeb(args) => web::run(&args),
    }
}
