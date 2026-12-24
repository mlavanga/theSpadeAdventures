//! Playing on this computer: in the browser, which is also how every other device in the network plays, or in a window.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Result, bail};

use crate::native::{GAME, SERVER, Target};
use crate::{proc, site, web};

/// How the server is started.
#[derive(clap::Args)]
pub struct Serve {
    /// Port of the server, instead of the one in config/thespade.toml
    #[arg(long)]
    port: Option<u16>,
    /// Only start the server, without a browser on this computer
    #[arg(long)]
    no_browser: bool,
    /// Folder with everything that the browser loads
    #[arg(long, default_value = site::FOLDER)]
    web: PathBuf,
}

#[derive(clap::Args)]
pub struct Play {
    #[command(flatten)]
    serve: Serve,
    /// Skip wasm-opt: ready minutes sooner, but the game runs a little slower
    #[arg(long)]
    fast: bool,
}

pub fn play(args: &Play) -> Result<()> {
    Target::this_computer()?.build(SERVER)?;
    site::build(&web::Args::game(
        args.serve.web.clone(),
        Vec::new(),
        web::Care::of_players(args.fast),
    ))?;
    serve(&args.serve)
}

pub fn serve(args: &Serve) -> Result<()> {
    let root = proc::root();
    let program = Target::this_computer()?.program(SERVER);
    for needed in [&program, &root.join(&args.web).join("index.html")] {
        if !needed.exists() {
            bail!("{} is missing. Build and start: cargo xtask play", needed.display());
        }
    }
    proc::become_program(&mut server(&program, &root, args))
}

fn server(program: &Path, root: &Path, args: &Serve) -> Command {
    let mut command = Command::new(program);
    command.current_dir(root).arg("--web").arg(root.join(&args.web));
    command.arg("--config").arg(root.join("config").join("thespade.toml"));
    if let Some(port) = args.port {
        command.arg("--port").arg(port.to_string());
    }
    if !args.no_browser {
        command.arg("--open");
    }
    command
}

/// The game in a window of its own, without browser and server.
pub fn desktop() -> Result<()> {
    let program = Target::this_computer()?.build(GAME)?;
    proc::become_program(Command::new(program).current_dir(proc::root()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_is_told_where_everything_lies() {
        let root = Path::new("game");
        let web = PathBuf::from("dist").join("web");
        let mut args = Serve {
            port: None,
            no_browser: false,
            web: web.clone(),
        };
        let call = |args: &Serve| {
            let call = server(Path::new("server"), root, args);
            call.get_args().map(PathBuf::from).collect::<Vec<_>>()
        };
        let (web, config) = (root.join(&web), root.join("config").join("thespade.toml"));
        let common = [Path::new("--web"), &web, Path::new("--config"), &config];
        assert_eq!(call(&args), [&common[..], &["--open".as_ref()]].concat());
        (args.port, args.no_browser) = (Some(8123), true);
        assert_eq!(
            call(&args),
            [&common[..], &["--port".as_ref(), "8123".as_ref()]].concat()
        );
    }
}
