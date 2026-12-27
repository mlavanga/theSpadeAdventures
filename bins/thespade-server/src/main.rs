//! `thespade-server`: serves the game to every device of the home network and keeps the one saved game (plan 6.6 and 6.7).
//!
//! `site` gives out the files, `api` the saved game and the settings, and `names` refuses whoever asks for a name that a stranger may own. One
//! more request: a route in `api::router` and a line in the table of its head comment. One more entry of the configuration: `config`. What the
//! player reads, in three languages: `texts/`.

mod api;
mod arguments;
mod config;
mod names;
mod network;
mod single;
mod site;
mod texts;

use std::io::IsTerminal;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use axum::Router;
use axum::middleware::from_fn_with_state;
use axum::response::IntoResponse;
use axum::serve::ListenerExt;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinSet;
use tower_http::csrf::{CsrfLayer, ProtectionError};
use tracing_subscriber::EnvFilter;
use ts_save::Store;

use crate::arguments::{Arguments, Says};
use crate::names::Name;
use crate::texts::{TEXTS, fill};

/// How long requests that are under way may take after Ctrl+C.
const LAST_REQUESTS: Duration = Duration::from_secs(3);

#[tokio::main]
async fn main() -> ExitCode {
    // For whoever looks for a fault, for example THESPADE_LOG=debug.
    let filter = EnvFilter::try_from_env("THESPADE_LOG").unwrap_or_else(|_| EnvFilter::new("warn"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let is_double_click = std::env::args_os().len() == 1;
    let arguments = Arguments::read(std::env::args_os().skip(1));
    let closes = arguments.as_ref().is_ok_and(|arguments| arguments.window);
    let result = match arguments {
        // Linux gives no window to a program that is started with a double click: nobody would see the address, or could end the server.
        Ok(arguments) if arguments.window && !is_seen() => match is_double_click {
            true => network::open_window(),
            // The window has been opened, and it is none in which one can read.
            false => Err(anyhow!(TEXTS.no_window.clone())),
        },
        Ok(arguments) => run(arguments).await,
        Err(error) => Err(error),
    };
    let Err(error) = result else {
        return ExitCode::SUCCESS;
    };
    eprintln!("{}\n{error}", TEXTS.failed);
    if closes && std::io::stdin().is_terminal() {
        // Otherwise the window closes before anybody has read this.
        eprintln!("{}", TEXTS.press_enter);
        let _ = std::io::stdin().read_line(&mut String::new());
    }
    ExitCode::FAILURE
}

/// Whether somebody can read what this program says. The other systems open a window of their own accord.
fn is_seen() -> bool {
    !cfg!(target_os = "linux") || std::io::stdout().is_terminal()
}

async fn run(arguments: Arguments) -> Result<()> {
    match arguments.says {
        Some(Says::Help) => {
            println!("{}", TEXTS.usage.trim());
            return Ok(());
        }
        Some(Says::Version) => {
            println!("thespade-server {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        None => {}
    }

    let home = Home::find();
    // First of all: whoever starts the program inside an archive should not find a configuration somewhere else afterwards.
    let web = arguments.web.unwrap_or(home.web);
    let start = web.join(site::START);
    if !start.is_file() {
        let start = std::path::absolute(&start).unwrap_or(start);
        bail!(fill(&TEXTS.no_game, &[("file", &start.display())]));
    }
    let file = arguments
        .config
        .unwrap_or_else(|| home.folder.join("config").join("thespade.toml"));
    let config = config::load(&file, |name| std::env::var_os(name), &mut |text| println!("{text}"))?;
    let data = arguments
        .data
        .unwrap_or_else(|| home.folder.join(&config.storage.folder));
    let data = std::path::absolute(&data).unwrap_or(data);
    let turn = match single::start(&data).await {
        single::Start::First(turn) => turn,
        single::Start::Second(address) => {
            println!("{}", fill(&TEXTS.runs_already, &[("address", &address)]));
            if arguments.open && network::open_browser(&address).is_err() {
                bail!(fill(&TEXTS.browser_not_opened, &[("address", &address)]));
            }
            return Ok(());
        }
    };
    let store = Store::new(config.storage.backend, &data);
    let api = api::router(store, config.storage.backend, config.settings);
    let app = router(&web, api, config.server.names);

    let bind = config.server.bind;
    let port = arguments.port.unwrap_or(config.server.port);
    let (port, listeners) = network::listen(bind, port, |text| println!("{text}")).await?;
    let address = if bind.is_unspecified() || bind.is_loopback() {
        format!("http://localhost:{port}")
    } else {
        address(bind, port)
    };
    turn.announce(&address);
    println!("\n{}\n", TEXTS.ready);
    println!("{}", fill(&TEXTS.this_computer, &[("address", &address)]));
    if bind.is_loopback() {
        println!("{}", fill(&TEXTS.only_here, &[("file", &file.display())]));
    } else if bind.is_unspecified() {
        let addresses = network::own_addresses();
        for own in &addresses {
            println!(
                "{}",
                fill(&TEXTS.other_devices, &[("address", &self::address(*own, port))])
            );
        }
        let remark = if addresses.is_empty() {
            &TEXTS.no_network
        } else {
            &TEXTS.firewall
        };
        println!("{remark}");
    }
    println!("\n{}", fill(&TEXTS.folders, &[("folder", &data.display())]));
    println!("{}", TEXTS.how_to_stop);
    if arguments.open && network::open_browser(&address).is_err() {
        println!("{}", fill(&TEXTS.browser_not_opened, &[("address", &address)]));
    }

    serve(listeners, app).await;
    println!("{}", TEXTS.goodbye);
    Ok(())
}

/// Where the game lies: beside this program in a package, otherwise in the folder of the project, from which it is started.
struct Home {
    folder: PathBuf,
    web: PathBuf,
}

impl Home {
    fn find() -> Self {
        let program = std::env::current_exe().ok();
        let folder = program.as_deref().and_then(Path::parent);
        match folder.filter(|folder| folder.join("web").is_dir()) {
            Some(folder) => Self {
                folder: folder.into(),
                web: folder.join("web"),
            },
            None => Self {
                folder: PathBuf::new(),
                web: Path::new("dist").join("web"),
            },
        }
    }
}

fn address(ip: IpAddr, port: u16) -> String {
    match ip {
        IpAddr::V4(ip) => format!("http://{ip}:{port}"),
        IpAddr::V6(ip) => format!("http://[{ip}]:{port}"),
    }
}

/// Game and interface under one address. Pages from elsewhere may not change anything. `names` are those that the player has added.
fn router(web: &Path, api: Router, names: Vec<Name>) -> Router {
    let refuse = |_: ProtectionError| api::Refusal::ForeignOrigin.into_response();
    let guard = from_fn_with_state(names.into(), names::guard);
    Router::new()
        .nest("/api", api)
        .merge(site::router(web))
        .layer(CsrfLayer::new().with_rejection_response(refuse))
        // Comes last here and is asked first, before anything is read or changed.
        .layer(guard)
}

/// Until the player ends the program.
async fn serve(listeners: Vec<TcpListener>, app: Router) {
    let (stop, stopping) = watch::channel(());
    let mut servers = JoinSet::new();
    for listener in listeners {
        // Small answers go out at once.
        let listener = listener.tap_io(|connection| {
            let _ = connection.set_nodelay(true);
        });
        let mut stopping = stopping.clone();
        let stopping = async move {
            let _ = stopping.changed().await;
        };
        servers.spawn(
            axum::serve(listener, app.clone())
                .with_graceful_shutdown(stopping)
                .into_future(),
        );
    }
    network::stopped().await;
    let _ = stop.send(());
    let _ = tokio::time::timeout(LAST_REQUESTS, servers.join_all()).await;
}
