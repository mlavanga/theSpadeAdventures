//! WebAssembly bundles. wasm-bindgen runs as a library, so its version always matches the lockfile and nothing has to be
//! installed. `wasm-opt` is used for shipping builds when it is on the PATH.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};
use clap::ValueEnum;
use flate2::Compression;
use flate2::write::GzEncoder;
use wasm_bindgen_cli_support::Bindgen;

use crate::{files, proc};

#[derive(Clone, Copy, PartialEq, Eq, Debug, ValueEnum)]
pub enum Backend {
    /// WebGL2 (baseline)
    Gl,
    /// WebGPU (enhanced)
    Gpu,
    /// Both bundles
    Both,
}

#[derive(clap::Args)]
pub struct Args {
    /// Package whose binary becomes the bundle
    #[arg(short, long, default_value = "thespade")]
    pub package: String,
    #[arg(long, value_enum, default_value_t = Backend::Gl)]
    pub backend: Backend,
    /// Extra cargo features, comma separated
    #[arg(long, value_delimiter = ',')]
    pub features: Vec<String>,
    /// Output folder; each backend gets its own subfolder
    #[arg(long, default_value = "dist/web")]
    pub out: PathBuf,
    /// Shipping build: drop names, run wasm-opt and compress for the network
    #[arg(long)]
    pub opt: bool,
}

impl Args {
    /// The game for WebGL2, which runs in every browser.
    pub fn game(out: PathBuf, features: Vec<String>, opt: bool) -> Self {
        Self {
            package: "thespade".into(),
            backend: Backend::Gl,
            features,
            out,
            opt,
        }
    }
}

pub fn run(args: &Args) -> Result<()> {
    let backends: &[&str] = match args.backend {
        Backend::Gl => &["gl"],
        Backend::Gpu => &["gpu"],
        Backend::Both => &["gl", "gpu"],
    };
    for backend in backends {
        let bytes = build(args, backend)?;
        println!("{backend}: {:.1} MiB of WebAssembly", bytes as f64 / (1024.0 * 1024.0));
    }
    Ok(())
}

/// Builds one bundle and returns the size of its WebAssembly file. Leaves the bundle alone if it is up to date.
pub fn build(args: &Args, backend: &str) -> Result<u64> {
    let mut features = args.features.clone();
    if backend == "gpu" {
        features.push("webgpu".into());
    }
    let mut cargo = proc::cargo();
    cargo.args([
        "build",
        "--profile",
        "web",
        "--target",
        "wasm32-unknown-unknown",
        "--package",
        &args.package,
    ]);
    if !features.is_empty() {
        cargo.args(["--features", &features.join(",")]);
    }
    proc::run(&mut cargo)?;

    let root = proc::root();
    let input = root
        .join("target/wasm32-unknown-unknown/web")
        .join(format!("{}.wasm", args.package));
    let out = root.join(&args.out).join(backend);
    let wasm = out.join(format!("{}_bg.wasm", args.package));
    // Says what the bundle was made from. Hidden files are neither served nor packed.
    let stamp = root.join(&args.out).join(format!(".{backend}"));
    let made_from = describe(&input, args.opt)?;
    if !wasm.exists() || std::fs::read_to_string(&stamp).ok().as_ref() != Some(&made_from) {
        // Nothing old may stay beside the new bundle, above all no compressed copy.
        if out.exists() {
            std::fs::remove_dir_all(&out).with_context(|| format!("remove {}", out.display()))?;
        }
        files::create_folder(&out)?;
        let mut bind = Command::new(std::env::current_exe()?);
        bind.arg("bind").arg(&input).arg(&out).args(args.opt.then_some("--opt"));
        proc::run(&mut bind)?;
        if args.opt {
            optimise(&wasm);
            compress(&out)?;
        }
        files::write(&stamp, &made_from)?;
    }
    Ok(std::fs::metadata(&wasm)
        .with_context(|| wasm.display().to_string())?
        .len())
}

/// Tells one build of the program from the next one.
fn describe(input: &Path, opt: bool) -> Result<String> {
    let about = std::fs::metadata(input).with_context(|| input.display().to_string())?;
    let (name, size, time) = (input.display(), about.len(), about.modified()?);
    Ok(format!("{name}\n{size} bytes\n{time:?}\noptimised: {opt}\n"))
}

/// wasm-bindgen as a process of its own. It takes more than 3 GB for the game, and the system gets them back only when the process
/// ends, while `cargo xtask play` goes on as long as somebody plays.
#[derive(clap::Args)]
pub struct Bind {
    input: PathBuf,
    out: PathBuf,
    #[arg(long)]
    opt: bool,
}

impl Bind {
    pub fn run(&self) -> Result<()> {
        bind(&self.input, &self.out, self.opt).with_context(|| format!("wasm-bindgen on {}", self.input.display()))
    }
}

/// Turns a compiled program into a module and its JavaScript glue, both named after the program.
fn bind(input: &Path, out: &Path, opt: bool) -> Result<()> {
    let name = input.file_stem().context("a file name")?.to_string_lossy();
    let wasm = without_unused_references(std::fs::read(input)?);
    Bindgen::new()
        .input_bytes(&name, wasm)
        .web(true)?
        .typescript(false)
        .remove_name_section(opt)
        .remove_producers_section(opt)
        .generate(out)
}

/// rustc marks every module with the feature `reference-types`, and for such a module wasm-bindgen insists on finding its
/// runtime. A program that uses nothing of wasm-bindgen, such as the empty shell of a spike, does not contain the runtime
/// and has no references to translate either, so the mark is switched off.
fn without_unused_references(mut wasm: Vec<u8>) -> Vec<u8> {
    let find = |bytes: &[u8]| wasm.windows(bytes.len()).position(|window| window == bytes);
    if find(b"__externref_table_alloc").is_none()
        && let Some(mark) = find(b"+\x0freference-types")
    {
        wasm[mark] = b'-';
    }
    wasm
}

/// Makes the program about a third of its size. An old wasm-opt may not know everything that rustc uses, and the game runs without it.
fn optimise(wasm: &Path) {
    println!("wasm-opt makes the bundle smaller: a few minutes");
    let result = Command::new("wasm-opt")
        .args(["-O2", "--all-features", "-o"])
        .arg(wasm)
        .arg(wasm)
        .status();
    let problem = match result {
        Ok(status) if status.success() => return,
        Ok(status) => format!("wasm-opt failed with {status}"),
        Err(error) => format!("wasm-opt is not available ({error})"),
    };
    println!("warning: {problem}; the bundle is larger than it needs to be");
}

/// Puts a compressed copy beside every file, which the server sends instead. Over plain http no browser takes more than gzip.
fn compress(folder: &Path) -> Result<()> {
    // The whole list comes first: a system may also list what appears while a folder is being read, and then every copy is packed in its turn.
    let files = std::fs::read_dir(folder)?.map(|entry| entry.map(|entry| entry.path()));
    let files: Vec<_> = files.collect::<std::io::Result<_>>()?;
    for file in files.iter().filter(|file| file.extension() != Some("gz".as_ref())) {
        let mut packed = file.clone().into_os_string();
        packed.push(".gz");
        let mut encoder = GzEncoder::new(File::create(packed)?, Compression::best());
        encoder.write_all(&std::fs::read(file)?)?;
        encoder.finish()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use flate2::read::GzDecoder;

    use super::*;

    /// What rustc makes of an empty `main`, reduced to the exported function and the list of target features.
    const EMPTY_PROGRAM: &[u8] = b"\0asm\x01\0\0\0\
        \x01\x07\x01\x60\x02\x7f\x7f\x01\x7f\
        \x03\x02\x01\0\
        \x07\x08\x01\x04main\0\0\
        \x0a\x06\x01\x04\0\x41\0\x0b\
        \0\x22\x0ftarget_features\x01+\x0freference-types";

    #[test]
    fn a_program_that_uses_nothing_of_wasm_bindgen_is_bundled() {
        let folder = tempfile::tempdir().unwrap();
        let input = folder.path().join("shell.wasm");
        std::fs::write(&input, EMPTY_PROGRAM).unwrap();
        bind(&input, folder.path(), false).unwrap();
        for file in ["shell.js", "shell_bg.wasm"] {
            assert!(folder.path().join(file).exists(), "{file} is missing");
        }
    }

    #[test]
    fn a_new_build_and_another_kind_of_bundle_are_noticed() {
        let folder = tempfile::tempdir().unwrap();
        let input = folder.path().join("shell.wasm");
        std::fs::write(&input, "one").unwrap();
        let first = describe(&input, false).unwrap();
        assert_eq!(first, describe(&input, false).unwrap());
        assert_ne!(first, describe(&input, true).unwrap());
        std::fs::write(&input, "two and more").unwrap();
        assert_ne!(first, describe(&input, false).unwrap());
    }

    #[test]
    fn every_file_is_packed_once_and_a_packed_copy_never() {
        let folder = tempfile::tempdir().unwrap();
        for (name, content) in [("game.js", "new"), ("game_bg.wasm", "program"), ("game.js.gz", "old")] {
            std::fs::write(folder.path().join(name), content).unwrap();
        }
        let names = || {
            let entries = std::fs::read_dir(folder.path()).unwrap();
            let mut names: Vec<_> = entries.map(|entry| entry.unwrap().file_name()).collect();
            names.sort();
            names
        };
        for _ in 0..2 {
            compress(folder.path()).unwrap();
            assert_eq!(names(), ["game.js", "game.js.gz", "game_bg.wasm", "game_bg.wasm.gz"]);
        }
        for (name, content) in [("game.js.gz", "new"), ("game_bg.wasm.gz", "program")] {
            let packed = File::open(folder.path().join(name)).unwrap();
            assert_eq!(std::io::read_to_string(GzDecoder::new(packed)).unwrap(), content);
        }
    }

    #[test]
    fn a_program_with_the_runtime_keeps_its_features() {
        let program = [EMPTY_PROGRAM, b"\0\x18\x17__externref_table_alloc"].concat();
        assert_eq!(without_unused_references(program.clone()), program);
    }
}
