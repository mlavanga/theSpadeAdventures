//! Ports, addresses, the browser and the terminal of this computer.

use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, UdpSocket};
use std::process::{Command, Stdio};
use std::time::Duration;

use anyhow::{Result, bail};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

use crate::texts::{TEXTS, fill};

/// So many ports are tried after the wished one, and then any free one.
const TRIES: u16 = 20;

/// Port and listeners: the one for `bind`, and one for `localhost` as IPv6 where it exists, because browsers try that first.
pub async fn listen(bind: IpAddr, wished: u16, say: impl Fn(String)) -> Result<(u16, Vec<TcpListener>)> {
    // The system chooses among the free ports if it is asked for port 0.
    let after = (1..=TRIES).filter_map(|step| wished.checked_add(step)).chain([0]);
    let mut taken = None;
    for port in [wished].into_iter().chain(after) {
        match try_port(bind, port).await {
            Ok((port, listeners)) => {
                if let Some(taken) = taken {
                    say(fill(&TEXTS.port_taken, &[("port", &taken), ("next", &port)]));
                }
                return Ok((port, listeners));
            }
            // Windows also keeps ports for itself and then speaks of permissions.
            Err(error) if matches!(error.kind(), ErrorKind::AddrInUse | ErrorKind::PermissionDenied) && port != 0 => {
                taken.get_or_insert(wished);
            }
            Err(cause) => {
                bail!(fill(
                    &TEXTS.no_port,
                    &[("port", &port), ("bind", &bind), ("cause", &cause)]
                ));
            }
        }
    }
    unreachable!("port 0 ends the loop")
}

async fn try_port(bind: IpAddr, port: u16) -> std::io::Result<(u16, Vec<TcpListener>)> {
    // Some systems let two programs share a port if their addresses differ. The browser would then find the other one.
    let other = timeout(
        Duration::from_millis(200),
        TcpStream::connect((Ipv4Addr::LOCALHOST, port)),
    );
    if port != 0 && matches!(other.await, Ok(Ok(_))) {
        return Err(ErrorKind::AddrInUse.into());
    }
    let main = TcpListener::bind((bind, port)).await?;
    let port = main.local_addr()?.port();
    let mut listeners = vec![main];
    if bind.is_ipv4() && (bind.is_unspecified() || bind.is_loopback()) {
        match TcpListener::bind((Ipv6Addr::LOCALHOST, port)).await {
            Ok(listener) => listeners.push(listener),
            Err(error) if error.kind() == ErrorKind::AddrInUse => return Err(error),
            // This computer has no IPv6.
            Err(_) => {}
        }
    }
    Ok((port, listeners))
}

/// Under which addresses other devices reach this computer.
///
/// The standard library cannot list the network cards. But a datagram socket that is told where to send knows from which address it would,
/// without sending anything. The first target stands for the way to the internet, the others for home networks without one.
pub fn own_addresses() -> Vec<IpAddr> {
    let targets = [
        "192.0.2.1",
        "192.168.0.1",
        "192.168.1.1",
        "192.168.178.1",
        "10.0.0.1",
        "172.16.0.1",
    ];
    let mut addresses = Vec::new();
    for target in targets {
        let from = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).and_then(|socket| {
            socket.connect((target, 9))?;
            socket.local_addr()
        });
        let Ok(from) = from.map(|address| address.ip()) else {
            continue;
        };
        if !from.is_loopback() && !from.is_unspecified() && !addresses.contains(&from) {
            addresses.push(from);
        }
    }
    addresses
}

/// Opens an address in the standard browser. Each system has a program for that.
pub fn open_browser(address: &str) -> std::io::Result<()> {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("rundll32");
        command.arg("url.dll,FileProtocolHandler");
        command
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    };
    // On some desktops of Linux the opener itself becomes the browser. In a terminal Ctrl+C goes to the whole process group of the server, so
    // the browser needs one of its own. On the other systems it does not belong to the server anyway.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command
        .arg(address)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

/// Runs this program once more, in the window of a terminal. Every desktop of Linux has a program of its own for that, and the first one stands
/// for the one that the player has chosen.
pub fn open_window() -> Result<()> {
    const TERMINALS: [(&str, &[&str]); 9] = [
        ("xdg-terminal-exec", &[]),
        ("konsole", &["-e"]),
        ("ptyxis", &["--"]),
        ("gnome-terminal", &["--"]),
        ("kgx", &["--"]),
        ("xfce4-terminal", &["-x"]),
        ("mate-terminal", &["-x"]),
        ("x-terminal-emulator", &["-e"]),
        ("xterm", &["-e"]),
    ];
    let program = std::env::current_exe()?;
    for (terminal, before) in TERMINALS {
        let mut command = Command::new(terminal);
        command.args(before).arg(&program).arg("--window");
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        // Some of them end at once and others when their window closes. Nothing here depends on it.
        if command.spawn().is_ok() {
            return Ok(());
        }
    }
    bail!(TEXTS.no_window.clone())
}

/// Returns when the player wants to end the program: Ctrl+C, a closed window or the end of the session.
pub async fn stopped() {
    let ctrl_c = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let system = async {
        use tokio::signal::unix::{SignalKind, signal};
        let (Ok(mut end), Ok(mut closed)) = (signal(SignalKind::terminate()), signal(SignalKind::hangup())) else {
            return std::future::pending().await;
        };
        tokio::select! {
            _ = end.recv() => {}
            _ = closed.recv() => {}
        }
    };
    #[cfg(windows)]
    let system = async {
        use tokio::signal::windows::{ctrl_break, ctrl_close, ctrl_shutdown};
        let (Ok(mut stop), Ok(mut close), Ok(mut shutdown)) = (ctrl_break(), ctrl_close(), ctrl_shutdown()) else {
            return std::future::pending().await;
        };
        tokio::select! {
            _ = stop.recv() => {}
            _ = close.recv() => {}
            _ = shutdown.recv() => {}
        }
    };
    #[cfg(not(any(unix, windows)))]
    let system = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {}
        () = system => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_taken_port_is_left_to_its_owner() {
        let owner = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let taken = owner.local_addr().unwrap().port();
        let said = std::cell::RefCell::new(Vec::new());
        let everywhere = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
        let (port, listeners) = listen(everywhere, taken, |text| said.borrow_mut().push(text))
            .await
            .unwrap();
        assert_ne!(port, taken);
        assert!(!listeners.is_empty());
        assert!(said.borrow()[0].contains(&taken.to_string()) && said.borrow()[0].contains(&port.to_string()));
    }

    #[test]
    fn addresses_are_those_of_a_network() {
        for address in own_addresses() {
            assert!(!address.is_loopback() && !address.is_unspecified(), "{address}");
        }
    }
}
