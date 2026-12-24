//! One server for one folder of saved games. A second start, such as a second double click, finds the one that runs.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};

/// Locked as long as the server runs. The system opens the lock even if the program is killed.
const LOCK: &str = "server.lock";
/// The address of that server. A file of its own, because on Windows nobody else can read a locked one.
const ADDRESS: &str = "server.txt";
/// The first server may still be starting. So long a second one waits for its address, and looks again after every pause.
const PATIENCE: Duration = Duration::from_secs(10);
const PAUSE: Duration = Duration::from_millis(100);

pub enum Start {
    First(Turn),
    /// The address of the server that runs.
    Second(String),
}

/// Of the one server of a folder.
pub struct Turn {
    /// `None` on a drive that knows no locks.
    _lock: Option<File>,
    address: PathBuf,
}

impl Turn {
    /// From now on a second start finds this server.
    pub fn announce(&self, address: &str) {
        // Without it the second server says that its port is taken, and takes the next one.
        let _ = fs::write(&self.address, address);
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.address);
    }
}

pub async fn start(folder: &Path) -> Start {
    let address = folder.join(ADDRESS);
    let _ = fs::create_dir_all(folder);
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join(LOCK));
    let mut waited = Duration::ZERO;
    let lock = loop {
        let Ok(file) = &lock else { break None };
        match file.try_lock() {
            Ok(()) => break lock.ok(),
            Err(fs::TryLockError::WouldBlock) if waited < PATIENCE => {
                if let Ok(running) = fs::read_to_string(&address)
                    && answers(&running).await
                {
                    return Start::Second(running);
                }
                sleep(PAUSE).await;
                waited += PAUSE;
            }
            Err(_) => break None,
        }
    };
    let turn = Turn { _lock: lock, address };
    // Of a server that was killed.
    let _ = fs::remove_file(&turn.address);
    Start::First(turn)
}

async fn answers(address: &str) -> bool {
    let Some(host) = address.strip_prefix("http://") else {
        return false;
    };
    matches!(timeout(PAUSE, TcpStream::connect(host)).await, Ok(Ok(_)))
}
