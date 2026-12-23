//! WebAssembly bundles. wasm-bindgen runs as a library, so its version always matches the lockfile and nothing has to be
//! installed. `wasm-opt` is used for shipping builds when it is on the PATH.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use clap::ValueEnum;
use wasm_bindgen_cli_support::Bindgen;

use crate::proc;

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
    /// Shipping build: drop names and run wasm-opt
    #[arg(long)]
    pub opt: bool,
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

/// Builds one bundle and returns the size of its WebAssembly file.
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
    std::fs::create_dir_all(&out).with_context(|| format!("create {}", out.display()))?;
    bind(&input, &out, args.opt).with_context(|| format!("wasm-bindgen on {}", input.display()))?;
    let wasm = out.join(format!("{}_bg.wasm", args.package));
    if args.opt {
        optimise(&wasm)?;
    }
    Ok(std::fs::metadata(&wasm)
        .with_context(|| wasm.display().to_string())?
        .len())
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

fn optimise(wasm: &Path) -> Result<()> {
    let result = Command::new("wasm-opt")
        .args(["-O2", "--all-features", "-o"])
        .arg(wasm)
        .arg(wasm)
        .status();
    match result {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => bail!("wasm-opt failed with {status}"),
        Err(error) => {
            println!("warning: wasm-opt not available ({error}); the bundle is larger than it needs to be");
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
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
    fn a_program_with_the_runtime_keeps_its_features() {
        let program = [EMPTY_PROGRAM, b"\0\x18\x17__externref_table_alloc"].concat();
        assert_eq!(without_unused_references(program.clone()), program);
    }
}
