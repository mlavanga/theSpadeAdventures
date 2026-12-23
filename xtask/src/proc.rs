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
pub fn cargo() -> Command {
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.current_dir(root());
    command
}

/// Runs a command with inherited output and fails when it fails.
pub fn run(command: &mut Command) -> Result<()> {
    let status = command.status().with_context(|| format!("cannot start {command:?}"))?;
    if !status.success() {
        bail!("{command:?} failed with {status}");
    }
    Ok(())
}

/// Runs a command, captures its output, and turns a failure into an error carrying that output.
pub fn capture(command: &mut Command) -> Result<Output> {
    let output = command.output().with_context(|| format!("cannot start {command:?}"))?;
    if !output.status.success() {
        bail!(
            "{command:?} failed with {}\n{}{}",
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
    fn every_step_runs_and_failures_are_named() {
        let steps = vec![
            Step::new("good", || Ok(String::new())),
            Step::new("bad", || bail!("expected")),
            Step::new("also good", || Ok("note".into())),
        ];
        assert_eq!(run_parallel(steps, 2), vec!["bad".to_string()]);
    }
}
