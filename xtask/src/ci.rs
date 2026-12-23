//! Quality gates G1 to G5 (plan section 7.1). Independent checks run side by side; cargo serialises compilation itself.

use std::io::BufReader;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use cargo_metadata::Message;

use crate::deps::{GROUPS, Group};
use crate::proc::{self, Step};
use crate::{denylist, deps, web};

/// Test programs running at the same time. Each one is multi-threaded, so a few already fill the machine.
const TEST_PROGRAMS: usize = 3;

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
    steps.extend(GROUPS.map(|group| Step::new(format!("G1 clippy {group:?}"), move || clippy(group))));
    let limit = steps.len();
    let mut failed = proc::run_parallel(steps, limit);
    let programs: Result<Vec<_>> = GROUPS.into_iter().map(test_programs).collect();
    match programs {
        Ok(programs) => {
            let steps = programs.into_iter().flatten().map(|program| {
                Step::new(format!("G2-G4 {}", program.name), move || {
                    quiet(
                        Command::new(&program.executable)
                            .current_dir(&program.directory)
                            .env("CARGO_MANIFEST_DIR", &program.directory)
                            .arg("--quiet"),
                    )
                })
            });
            failed.extend(proc::run_parallel(steps.collect(), TEST_PROGRAMS));
        }
        Err(error) => {
            println!("FAIL  test build\n{error:#}\n");
            failed.push("test build".into());
        }
    }
    if !args.quick {
        // Separate profile directories, so these two do not wait for each other's build lock.
        failed.extend(proc::run_parallel(
            vec![
                Step::new("G5 native release", || {
                    quiet(proc::cargo().args([
                        "build",
                        "--release",
                        "--quiet",
                        "-p",
                        "thespade",
                        "-p",
                        "thespade-server",
                    ]))
                }),
                Step::new("G5 web bundles", web_bundles),
            ],
            2,
        ));
    }
    if failed.is_empty() {
        println!("all gates passed");
        return Ok(());
    }
    bail!("{} step(s) failed: {}", failed.len(), failed.join(", "))
}

fn clippy(group: Group) -> Result<String> {
    let mut cargo = proc::cargo();
    cargo.arg("clippy").args(deps::selection(group)?);
    quiet(cargo.args(["--all-targets", "--quiet", "--", "-D", "warnings"]))
}

fn quiet(command: &mut Command) -> Result<String> {
    proc::capture(command).map(|_| String::new())
}

fn web_bundles() -> Result<String> {
    let args = web::Args {
        package: "thespade".into(),
        backend: web::Backend::Both,
        features: Vec::new(),
        out: "dist/web".into(),
        opt: false,
    };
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

/// Compiles the tests of one group and lists the resulting programs.
fn test_programs(group: Group) -> Result<Vec<TestProgram>> {
    let mut child = proc::cargo()
        .arg("test")
        .args(deps::selection(group)?)
        .args(["--no-run", "--quiet", "--message-format=json-render-diagnostics"])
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
