//! What the player of the desktop program reads when the game cannot start or go on, or will be very slow. Windows gives such a program no
//! console, and on the other systems nobody looks into one. So the message comes in a window of the system, which every system can open
//! with a program of its own.

use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use ts_i18n::{Value, key};

/// Longest technical detail that is shown.
const LONGEST: usize = 300;

/// The systems show another sign for each.
#[derive(Clone, Copy)]
enum Weight {
    Warning,
    Error,
}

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
    show(
        &ts_i18n::fill(key!("guasto-finestra"), &[("motivo", Value::from(reason))]),
        Weight::Error,
    );
}

/// The program was copied without its folder, or it was started inside an archive.
pub fn tell_of_missing_files() {
    show(&ts_i18n::text(key!("guasto-cartella")), Weight::Error);
}

/// The processor draws, because the graphics card has no driver or there is none.
pub fn tell_of_slowness() {
    show(&ts_i18n::text(key!("guasto-lento")), Weight::Warning);
}

/// The window stays open after the game has ended, and the game does not wait for it.
fn show(text: &str, weight: Weight) {
    let is_open = ways(crate::TITLE, text, weight).into_iter().any(|mut way| {
        way.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        way.spawn().is_ok()
    });
    if !is_open {
        eprintln!("{text}");
    }
}

#[cfg(windows)]
fn ways(title: &str, text: &str, weight: Weight) -> Vec<Command> {
    use std::os::windows::process::CommandExt;
    const NO_CONSOLE: u32 = 0x0800_0000;
    // The texts come as variables, so that no character in them means anything to the script.
    let script = "Add-Type -AssemblyName System.Windows.Forms; \
                  [void][System.Windows.Forms.MessageBox]::Show($env:THESPADE_TEXT, $env:THESPADE_TITLE, 'OK', $env:THESPADE_SIGN)";
    let sign = match weight {
        Weight::Warning => "Warning",
        Weight::Error => "Error",
    };
    let mut powershell = Command::new("powershell");
    powershell.args(["-NoProfile", "-Command", script]);
    powershell
        .env("THESPADE_TEXT", text)
        .env("THESPADE_TITLE", title)
        .env("THESPADE_SIGN", sign);
    powershell.creation_flags(NO_CONSOLE);
    vec![powershell]
}

#[cfg(target_os = "macos")]
fn ways(title: &str, text: &str, weight: Weight) -> Vec<Command> {
    let dialog = match weight {
        Weight::Warning => {
            "display dialog theText with title theTitle buttons {\"OK\"} default button 1 with icon caution"
        }
        Weight::Error => "display dialog theText with title theTitle buttons {\"OK\"} default button 1 with icon stop",
    };
    let mut script = Command::new("osascript");
    script.args(["-e", "on run {theTitle, theText}"]);
    script.args(["-e", dialog]);
    script.args(["-e", "end run", title, text]);
    vec![script]
}

#[cfg(not(any(windows, target_os = "macos")))]
fn ways(title: &str, text: &str, weight: Weight) -> Vec<Command> {
    let (of_kde, of_gnome) = match weight {
        Weight::Warning => ("--sorry", "--warning"),
        Weight::Error => ("--error", "--error"),
    };
    // KDE, GNOME and most others, and what every X server once had.
    let mut kde = Command::new("kdialog");
    kde.args(["--title", title, of_kde, text]);
    let mut gnome = Command::new("zenity");
    gnome.args([of_gnome, "--no-markup", "--title", title, "--text", text]);
    let mut others = Command::new("xmessage");
    others.args(["-center", "-title", title, text]);
    vec![kde, gnome, others]
}
