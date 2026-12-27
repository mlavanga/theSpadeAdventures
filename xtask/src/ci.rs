//! Quality gates G1 to G5 (plan section 7.1). Independent checks run side by side; cargo serialises compilation itself.

use std::io::BufReader;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};

use anyhow::{Context, Result, bail};
use cargo_metadata::Message;

use crate::deps::{GROUPS, Group};
use crate::native::{GAME, SERVER, Target};
use crate::proc::{self, Step};
use crate::{denylist, deps, web};

/// Test programs running at the same time. Each one is multi-threaded, so a few already fill the machine.
const TEST_PROGRAMS: usize = 3;

/// Packages of the native release, one cargo call each. In a common call the features of the server reach `serde_core` and
/// `tracing` below the engine, and then no other release build, such as the benchmark of a spike, can reuse that engine.
const SHIPPED: [&str; 2] = [GAME, SERVER];

/// Tests for Node: folders with nothing else in them, and single files. They need neither a browser nor a phone.
const SCRIPT_TESTS: [&str; 8] = [
    "bins/thespade-server/page-tests",
    "e2e/tests",
    // Whether every file by others stands in assets/LICENSES.md, as it is
    "spikes/s7-character/tools/tests/licences.test.mjs",
    // `emulator.test.mjs` beside them plays on the virtual phone, so it is not one of them
    "e2e/touch/touch.test.mjs",
    "e2e/touch/review.test.mjs",
    "e2e/touch/simulator.test.mjs",
    "e2e/touch/phone/phone.test.mjs",
    "e2e/touch/phone/signature.test.mjs",
];

/// The tests in here load `e2e/play/touch.mjs`, and that one the packages which open a browser.
const WITH_PACKAGES: &str = "e2e/touch";

#[derive(clap::Args)]
pub struct Args {
    /// Style, rules and tests only: skip the release and web builds (G5)
    #[arg(long)]
    pub quick: bool,
}

pub fn run(args: &Args) -> Result<()> {
    let mut steps = vec![
        Step::new("G1 rustfmt", || quiet(proc::cargo().args(["fmt", "--all", "--check"]))),
        Step::new("G1 dependency rules", deps::check),
        Step::new("G1 name denylist", denylist::check),
    ];
    steps.extend(GROUPS.map(|group| Step::new(format!("G1 clippy {group:?}"), move || quiet(&mut clippy(group)?))));
    let limit = steps.len();
    let mut failed = proc::run_parallel(steps, limit);
    let (programs, not_built) = build_tests(test_programs);
    failed.extend(not_built);
    let tests = programs.into_iter().map(|program| {
        Step::new(format!("G2-G4 {}", program.name), move || {
            quiet(
                Command::new(&program.executable)
                    .current_dir(&program.directory)
                    .env("CARGO_MANIFEST_DIR", &program.directory)
                    .arg("--quiet"),
            )
        })
    });
    let mut tests: Vec<_> = tests.collect();
    tests.push(Step::new("G4 web page and playing script", scripts));
    failed.extend(proc::run_parallel(tests, TEST_PROGRAMS));
    if !args.quick {
        // Native and web builds have separate profile directories, so they do not wait for each other's build lock.
        let mut steps = vec![Step::new("G5 web bundles", web_bundles)];
        steps.extend(SHIPPED.map(|package| {
            Step::new(format!("G5 native release {package}"), move || {
                let target = Target::this_computer()?;
                quiet(target.release(package)?.env("CARGO_TERM_QUIET", "true"))
            })
        }));
        let limit = steps.len();
        failed.extend(proc::run_parallel(steps, limit));
    }
    if failed.is_empty() {
        println!("all gates passed");
        return Ok(());
    }
    bail!("{} step(s) failed: {}", failed.len(), failed.join(", "))
}

fn clippy(group: Group) -> Result<Command> {
    let mut cargo = proc::cargo();
    cargo.arg("clippy").args(deps::selection(group)?);
    cargo.args(["--all-targets", "--quiet", "--", "-D", "warnings"]);
    Ok(cargo)
}

fn test_build(group: Group) -> Result<Command> {
    let mut cargo = proc::cargo();
    cargo.arg("test").args(deps::selection(group)?);
    cargo.args(["--no-run", "--quiet", "--message-format=json-render-diagnostics"]);
    Ok(cargo)
}

/// Kept apart from the folder that is played and packed.
const BUNDLES: &str = "dist/ci";

/// Tests of what is written in JavaScript. Nobody needs Node to build or play the game, so it may be missing.
fn scripts() -> Result<String> {
    if Command::new("node").arg("--version").output().is_err() {
        return Ok("SKIPPED, Node is not installed".into());
    }
    let has_packages = proc::root().join("e2e/node_modules").is_dir();
    let mut node = Command::new("node");
    node.current_dir(proc::root()).arg("--test");
    for tests in script_tests(has_packages).map(|tests| proc::root().join(tests)) {
        if tests.is_dir() {
            for entry in std::fs::read_dir(tests)? {
                node.arg(entry?.path());
            }
        } else {
            node.arg(tests);
        }
    }
    let note = quiet(&mut node)?;
    if has_packages {
        return Ok(note);
    }
    Ok(format!("SKIPPED {WITH_PACKAGES}, `npm --prefix e2e ci` was never run"))
}

/// Those that can run on this computer.
fn script_tests(has_packages: bool) -> impl Iterator<Item = &'static str> {
    let can_run = move |tests: &&str| has_packages || !tests.starts_with(WITH_PACKAGES);
    SCRIPT_TESTS.into_iter().filter(can_run)
}

fn quiet(command: &mut Command) -> Result<String> {
    proc::capture(command).map(|_| String::new())
}

fn web_bundles() -> Result<String> {
    let args = web::Args::game(BUNDLES.into(), Vec::new(), web::Care::Plain);
    let mib = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
    let gl = web::build(&args, "gl")?;
    let gpu = web::build(&args, "gpu")?;
    Ok(format!("gl {:.1} MiB, gpu {:.1} MiB", mib(gl), mib(gpu)))
}

struct TestProgram {
    name: String,
    executable: PathBuf,
    directory: PathBuf,
}

/// Compiles the tests group by group. Returns the programs and the names of the groups that failed: a group that does not
/// compile never hides the results of the others.
fn build_tests(build: impl Fn(Group) -> Result<Vec<TestProgram>> + Sync) -> (Vec<TestProgram>, Vec<String>) {
    let programs = Mutex::new(Vec::new());
    let steps = GROUPS.map(|group| {
        let (build, programs) = (&build, &programs);
        Step::new(format!("G2-G4 test build {group:?}"), move || {
            let built = build(group)?;
            let note = format!("{} programs", built.len());
            programs.lock().unwrap_or_else(PoisonError::into_inner).extend(built);
            Ok(note)
        })
    });
    let failed = proc::run_parallel(steps.into(), 1);
    (programs.into_inner().unwrap_or_else(PoisonError::into_inner), failed)
}

/// Compiles the tests of one group and lists the resulting programs.
fn test_programs(group: Group) -> Result<Vec<TestProgram>> {
    let mut child = test_build(group)?
        .stdout(Stdio::piped())
        .spawn()
        .context("cargo test --no-run")?;
    let stdout = child.stdout.take().context("cargo output")?;
    let mut programs = Vec::new();
    for message in Message::parse_stream(BufReader::new(stdout)) {
        let Message::CompilerArtifact(artifact) = message? else {
            continue;
        };
        let (true, Some(executable)) = (artifact.profile.test, artifact.executable) else {
            continue;
        };
        let directory = artifact.manifest_path.parent().context("manifest folder")?;
        let package = directory.file_name().unwrap_or("?");
        programs.push(TestProgram {
            name: format!("{package}/{}", artifact.target.name),
            executable: executable.into_std_path_buf(),
            directory: directory.to_path_buf().into_std_path_buf(),
        });
    }
    let status = child.wait()?;
    if !status.success() {
        bail!("cargo test --no-run failed with {status}");
    }
    Ok(programs)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Packages that a cargo call selects, after checking that it selects them one by one.
    fn selected(call: &Command) -> Vec<String> {
        let arguments: Vec<_> = call.get_args().map(|argument| argument.to_string_lossy()).collect();
        let everything = |argument: &str| argument.contains("workspace") || argument == "--all";
        assert!(!arguments.iter().any(|argument| everything(argument)), "{arguments:?}");
        let pairs = arguments.iter().zip(arguments.iter().skip(1));
        pairs
            .filter(|(flag, _)| *flag == "-p")
            .map(|(_, package)| package.to_string())
            .collect()
    }

    #[test]
    fn script_tests_are_there_and_those_with_packages_can_be_left_out() {
        for tests in script_tests(true) {
            assert!(proc::root().join(tests).exists(), "{tests}");
        }
        assert_eq!(script_tests(true).count(), SCRIPT_TESTS.len());
        assert_eq!(script_tests(false).collect::<Vec<_>>(), SCRIPT_TESTS[..3]);
    }

    #[test]
    fn lint_and_test_builds_are_one_call_per_group() {
        for call in [clippy as fn(Group) -> Result<Command>, test_build] {
            for group in GROUPS {
                let mut expected = deps::selection(group).unwrap();
                expected.retain(|argument| argument != "-p");
                assert!(!expected.is_empty(), "{group:?} has no packages");
                assert_eq!(selected(&call(group).unwrap()), expected);
            }
        }
    }

    #[test]
    fn the_game_and_the_server_are_released_by_separate_calls() {
        let target = Target::this_computer().unwrap();
        let calls = SHIPPED.map(|package| selected(&target.release(package).unwrap()));
        assert_eq!(calls, [["thespade"], ["thespade-server"]]);
    }

    #[test]
    fn a_group_that_does_not_compile_is_named_and_the_others_still_run() {
        let (programs, failed) = build_tests(|group| match group {
            Group::Pure => bail!("expected"),
            Group::Engine | Group::Host => Ok(vec![TestProgram {
                name: format!("{group:?}"),
                executable: PathBuf::new(),
                directory: PathBuf::new(),
            }]),
        });
        assert_eq!(failed, ["G2-G4 test build Pure"]);
        let names: Vec<_> = programs.into_iter().map(|program| program.name).collect();
        assert_eq!(names, ["Engine", "Host"]);
    }
}
