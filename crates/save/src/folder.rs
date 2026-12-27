//! Where the desktop program and the app for iPhone and iPad keep their data. An app for Android learns its folder from the system when it
//! starts, see `ts_net`.

use std::ffi::OsString;
use std::path::PathBuf;

/// The folder that the system gives a program for its data, or the one that the variable `THESPADE_STORAGE_FOLDER` names. `None` if the
/// system names none.
pub fn data_folder() -> Option<PathBuf> {
    folder_on(std::env::consts::OS, std::env::home_dir(), |name| {
        std::env::var_os(name)
    })
}

fn folder_on(system: &str, home: Option<PathBuf>, variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let set = |name| variable(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    if let Some(chosen) = set("THESPADE_STORAGE_FOLDER") {
        return Some(chosen);
    }
    let (folder, name) = match system {
        // Nobody there has a home folder. What the variable names is `/data`, and that belongs to the system.
        "android" => return None,
        "windows" => {
            let usual = || home.map(|home| home.join("AppData").join("Roaming"));
            (set("APPDATA").or_else(usual), "TheSpade Adventures")
        }
        // On an iPhone or an iPad the home folder is the one that nobody but the app may open.
        "macos" | "ios" => {
            let usual = home.map(|home| home.join("Library").join("Application Support"));
            (usual, "TheSpade Adventures")
        }
        _ => {
            let usual = || home.map(|home| home.join(".local").join("share"));
            // The rule for this variable: a relative path does not count.
            let chosen = set("XDG_DATA_HOME").filter(|folder| folder.is_absolute());
            (chosen.or_else(usual), "thespade-adventures")
        }
    };
    folder.map(|folder| folder.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_system_has_its_own_place() {
        let home = || Some(PathBuf::from("home"));
        let nothing = |_: &str| None;
        let folder = |system| folder_on(system, home(), nothing).unwrap();
        let home = PathBuf::from("home");
        assert_eq!(
            folder("windows"),
            home.join("AppData").join("Roaming").join("TheSpade Adventures")
        );
        for apple in ["macos", "ios"] {
            assert_eq!(
                folder(apple),
                home.join("Library")
                    .join("Application Support")
                    .join("TheSpade Adventures")
            );
        }
        assert_eq!(
            folder("linux"),
            home.join(".local").join("share").join("thespade-adventures")
        );
        assert_eq!(folder_on("linux", None, nothing), None);
        assert_eq!(folder_on("android", Some("/data".into()), nothing), None);
    }

    #[test]
    fn the_system_and_the_player_can_choose_another_place() {
        let chosen = std::env::temp_dir();
        let only = |name: &'static str, value: PathBuf| {
            move |asked: &str| (asked == name).then(|| value.clone().into_os_string())
        };
        assert_eq!(
            folder_on("windows", None, only("APPDATA", chosen.clone())),
            Some(chosen.join("TheSpade Adventures"))
        );
        assert_eq!(
            folder_on("linux", None, only("XDG_DATA_HOME", chosen.clone())),
            Some(chosen.join("thespade-adventures"))
        );
        assert_eq!(folder_on("linux", None, only("XDG_DATA_HOME", "relative".into())), None);
        for system in ["windows", "macos", "linux"] {
            let folder = folder_on(system, None, only("THESPADE_STORAGE_FOLDER", "here".into()));
            assert_eq!(folder, Some("here".into()));
        }
    }
}
