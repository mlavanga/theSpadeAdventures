//! What the player of the desktop program reads when the game cannot go on. Windows gives such a program no console, and on the other systems
//! nobody looks into one. So the message comes in a window of the system, which every system can open with a program of its own.

use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use ts_i18n::{Value, key};

/// Longest technical detail that is shown.
const LONGEST: usize = 300;

/// From now on the player is told when the program breaks down, for example because there is no graphics card that it could use.
pub fn watch() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        before(panic);
        tell(panic.payload_as_str().unwrap_or_default());
    }));
}

/// Says that the game has stopped, and why. Only once: what breaks after that is a consequence.
pub fn tell(reason: &str) {
    static IS_TOLD: AtomicBool = AtomicBool::new(false);
    if IS_TOLD.swap(true, Ordering::Relaxed) {
        return;
    }
    let reason: String = reason.chars().take(LONGEST).collect();
    let text = ts_i18n::fill(key!("guasto-finestra"), &[("motivo", Value::from(reason))]);
    // The window stays open after the game has ended.
    let is_open = ways(crate::TITLE, &text).into_iter().any(|mut way| {
        way.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        way.spawn().is_ok()
    });
    if !is_open {
        eprintln!("{text}");
    }
}

#[cfg(windows)]
fn ways(title: &str, text: &str) -> Vec<Command> {
    use std::os::windows::process::CommandExt;
    const NO_CONSOLE: u32 = 0x0800_0000;
    // The texts come as variables, so that no character in them means anything to the script.
    let script = "Add-Type -AssemblyName System.Windows.Forms; \
                  [void][System.Windows.Forms.MessageBox]::Show($env:THESPADE_TEXT, $env:THESPADE_TITLE, 'OK', 'Error')";
    let mut powershell = Command::new("powershell");
    powershell.args(["-NoProfile", "-Command", script]);
    powershell.env("THESPADE_TEXT", text).env("THESPADE_TITLE", title);
    powershell.creation_flags(NO_CONSOLE);
    vec![powershell]
}

#[cfg(target_os = "macos")]
fn ways(title: &str, text: &str) -> Vec<Command> {
    let mut script = Command::new("osascript");
    script.args(["-e", "on run {theTitle, theText}"]);
    script.args([
        "-e",
        "display dialog theText with title theTitle buttons {\"OK\"} default button 1 with icon stop",
    ]);
    script.args(["-e", "end run", title, text]);
    vec![script]
}

#[cfg(not(any(windows, target_os = "macos")))]
fn ways(title: &str, text: &str) -> Vec<Command> {
    // KDE, GNOME and most others, and what every X server once had.
    let mut kde = Command::new("kdialog");
    kde.args(["--title", title, "--error", text]);
    let mut gnome = Command::new("zenity");
    gnome.args(["--error", "--no-markup", "--title", title, "--text", text]);
    let mut others = Command::new("xmessage");
    others.args(["-center", "-title", title, text]);
    vec![kde, gnome, others]
}
