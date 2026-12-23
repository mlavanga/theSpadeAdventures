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
    Bindgen::new()
        .input_path(&input)
        .web(true)?
        .typescript(false)
        .remove_name_section(args.opt)
        .remove_producers_section(args.opt)
        .generate(&out)
        .with_context(|| format!("wasm-bindgen on {}", input.display()))?;
    let wasm = out.join(format!("{}_bg.wasm", args.package));
    if args.opt {
        optimise(&wasm)?;
    }
    Ok(std::fs::metadata(&wasm)
        .with_context(|| wasm.display().to_string())?
        .len())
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
