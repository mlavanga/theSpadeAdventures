//! Child processes: the right `cargo`, the workspace root, and independent steps running side by side.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

/// Workspace root, derived from this crate's location.
pub fn root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap_or(manifest).to_path_buf()
}

/// `cargo` as chosen by the toolchain that started xtask, run from the workspace root.
///
/// `cargo run` describes xtask in environment variables, and the build script of `ring` watches some of them. They are
/// removed here: otherwise every change between a gate and a direct cargo call compiles `ring` and both servers again.
pub fn cargo() -> Command {
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.current_dir(root());
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy();
        if text.starts_with("CARGO_PKG_") || text.starts_with("CARGO_MANIFEST_") {
            command.env_remove(&name);
        }
    }
    command
}

/// Under this name Linux finds the program that runs, even if its file is gone.
const THIS_PROGRAM: &str = "/proc/self/exe";

/// This very program once more, as a process of its own. A long build may outlive its file, because whoever changes xtask and calls it meanwhile
/// replaces that.
pub fn myself() -> Result<Command> {
    if cfg!(target_os = "linux") {
        return Ok(Command::new(THIS_PROGRAM));
    }
    Ok(Command::new(std::env::current_exe()?))
}

/// A command as somebody would type it.
fn spell(command: &Command) -> String {
    let program = match command.get_program() {
        program if program == THIS_PROGRAM => env!("CARGO_PKG_NAME").as_ref(),
        program => Path::new(program).file_stem().unwrap_or(program),
    };
    let words = std::iter::once(program).chain(command.get_args());
    words.map(|word| word.to_string_lossy()).collect::<Vec<_>>().join(" ")
}

/// Runs a command with inherited output and fails when it fails.
pub fn run(command: &mut Command) -> Result<()> {
    let status = command.status();
    let status = status.with_context(|| format!("cannot start {}", spell(command)))?;
    if !status.success() {
        bail!("{} failed with {status}", spell(command));
    }
    Ok(())
}

/// Goes on as this program, which is the last thing that a command does. So Ctrl+C reaches only that one, and the prompt waits for its last
/// word. Windows cannot do that: there it is a child, and cargo has a word to say about Ctrl+C as well.
pub fn become_program(command: &mut Command) -> Result<()> {
    #[cfg(unix)]
    {
        let error = std::os::unix::process::CommandExt::exec(command);
        Err(error).with_context(|| format!("cannot start {}", spell(command)))
    }
    #[cfg(not(unix))]
    run(command)
}

/// Runs a command, captures its output, and turns a failure into an error carrying that output.
pub fn capture(command: &mut Command) -> Result<Output> {
    let output = command.output();
    let output = output.with_context(|| format!("cannot start {}", spell(command)))?;
    if !output.status.success() {
        bail!(
            "{} failed with {}\n{}{}",
            spell(command),
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(output)
}

/// A named step of a gate.
pub struct Step<'a> {
    pub name: String,
    pub work: Box<dyn FnOnce() -> Result<String> + Send + 'a>,
}

impl<'a> Step<'a> {
    pub fn new(name: impl Into<String>, work: impl FnOnce() -> Result<String> + Send + 'a) -> Self {
        Self {
            name: name.into(),
            work: Box::new(work),
        }
    }
}

/// Runs independent steps at most `limit` at a time, prints one line per step, and returns the names that failed.
/// Every step runs even when another one fails, so a single run reports everything that is wrong.
pub fn run_parallel(steps: Vec<Step<'_>>, limit: usize) -> Vec<String> {
    let queue = std::sync::Mutex::new(steps.into_iter().collect::<std::collections::VecDeque<_>>());
    let failed = std::sync::Mutex::new(Vec::new());
    thread::scope(|scope| {
        for _ in 0..limit.max(1) {
            scope.spawn(|| {
                loop {
                    let step = queue.lock().map(|mut steps| steps.pop_front()).unwrap_or_default();
                    let Some(step) = step else { break };
                    let started = Instant::now();
                    let result = (step.work)();
                    report(&step.name, started.elapsed(), &result);
                    if result.is_err()
                        && let Ok(mut failed) = failed.lock()
                    {
                        failed.push(step.name);
                    }
                }
            });
        }
    });
    failed.into_inner().unwrap_or_default()
}

fn report(name: &str, took: Duration, result: &Result<String>) {
    let seconds = took.as_secs_f32();
    match result {
        Ok(note) if note.is_empty() => println!("ok    {name} ({seconds:.1} s)"),
        Ok(note) => println!("ok    {name} ({seconds:.1} s) {note}"),
        Err(error) => println!("FAIL  {name} ({seconds:.1} s)\n{error:#}\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_cargo_calls_do_not_inherit_the_description_of_xtask() {
        let cargo = cargo();
        let removed: Vec<_> = cargo.get_envs().filter(|(_, value)| value.is_none()).collect();
        // Cargo describes a package to its tests in the same way as to a program started with `cargo run`.
        for name in ["CARGO_MANIFEST_DIR", "CARGO_PKG_NAME", "CARGO_PKG_VERSION_MAJOR"] {
            assert!(std::env::var_os(name).is_some(), "{name} is not set for tests");
            assert!(
                removed.contains(&(name.as_ref(), None)),
                "{name} reaches the nested cargo"
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_long_build_goes_on_when_somebody_replaces_the_tool() {
        const IS_COPY: &str = "XTASK_TEST_IS_COPY";
        let this = std::env::current_exe().unwrap();
        if std::env::var_os(IS_COPY).is_some() {
            std::fs::remove_file(this).unwrap();
            capture(myself().unwrap().arg("--list")).unwrap();
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let copy = folder.path().join("xtask");
        // Another process writes it: Linux does not run a file that somebody has open for writing, and whatever another test starts meanwhile
        // would keep it open for a moment.
        capture(Command::new("cp").arg(this).arg(&copy)).unwrap();
        let name = "proc::tests::a_long_build_goes_on_when_somebody_replaces_the_tool";
        capture(Command::new(&copy).args(["--exact", name]).env(IS_COPY, "1")).unwrap();
        assert!(!copy.exists(), "the copy has run this test");
    }

    #[test]
    fn a_command_that_fails_is_named_as_somebody_would_type_it() {
        let failed = run(cargo()
            .args(["no-such-command", "-p", "thespade"])
            .stderr(std::process::Stdio::null()));
        let failed = failed.unwrap_err().to_string();
        assert!(
            failed.starts_with("cargo no-such-command -p thespade failed with exit"),
            "{failed}"
        );
        let missing = capture(&mut Command::new("no-such-program")).unwrap_err().to_string();
        assert_eq!(missing, "cannot start no-such-program");
        #[cfg(target_os = "linux")]
        {
            let failed = capture(myself().unwrap().arg("--no-such-option"))
                .unwrap_err()
                .to_string();
            assert!(failed.starts_with("xtask --no-such-option failed with"), "{failed}");
        }
    }

    #[test]
    fn every_step_runs_and_failures_are_named() {
        let steps = vec![
            Step::new("good", || Ok(String::new())),
            Step::new("bad", || bail!("expected")),
            Step::new("also good", || Ok("note".into())),
        ];
        assert_eq!(run_parallel(steps, 2), vec!["bad".to_string()]);
    }
}
