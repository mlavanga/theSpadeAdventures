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
use wasmparser::{Validator, WasmFeatures};

use crate::{anonymous, files, proc, site};

#[derive(Clone, Copy, PartialEq, Eq, Debug, ValueEnum)]
pub enum Backend {
    /// WebGL2 (baseline)
    Gl,
    /// WebGPU (enhanced)
    Gpu,
    /// Both bundles
    Both,
}

/// How much work goes into a bundle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Care {
    /// For whoever works on the game: the messages of the browser name every function.
    Plain,
    /// Without names, and packed for the network.
    Packed,
    /// The same, and wasm-opt goes over it for some minutes: a little smaller and faster.
    Best,
}

impl Care {
    /// What a player gets.
    pub fn of_players(is_in_a_hurry: bool) -> Self {
        if is_in_a_hurry { Self::Packed } else { Self::Best }
    }
}

/// The package of the game itself
const GAME: &str = "thespade";

/// What wasm-opt does. It may use what the program itself uses (its section `target_features`) and nothing newer: see [`check`].
const OPTIMISE: &str = "-O2";

#[derive(clap::Args)]
pub struct Args {
    /// Package whose binary becomes the bundle
    #[arg(short, long, default_value = GAME)]
    pub package: String,
    /// An example of the package instead of its binary
    #[arg(long)]
    pub example: Option<String>,
    #[arg(long, value_enum, default_value_t = Backend::Gl)]
    pub backend: Backend,
    /// Extra cargo features, comma separated
    #[arg(long, value_delimiter = ',')]
    pub features: Vec<String>,
    /// Output folder; each backend gets its own subfolder, and the game its page and its assets beside them
    #[arg(long, default_value = "dist/web")]
    pub out: PathBuf,
    /// As players get it: without names, packed for the network, and gone over by wasm-opt, which takes some minutes
    #[arg(long)]
    pub opt: bool,
    /// The same without wasm-opt
    #[arg(long, conflicts_with = "opt")]
    pub packed: bool,
}

impl Args {
    /// The game for WebGL2, which runs in every browser.
    pub fn game(out: PathBuf, features: Vec<String>, care: Care) -> Self {
        Self {
            package: GAME.into(),
            example: None,
            backend: Backend::Gl,
            features,
            out,
            opt: care == Care::Best,
            packed: care == Care::Packed,
        }
    }

    fn care(&self) -> Care {
        match (self.opt, self.packed) {
            (true, _) => Care::Best,
            (_, true) => Care::Packed,
            _ => Care::Plain,
        }
    }

    /// The compiled program and the name of its bundle.
    fn program(&self) -> (PathBuf, &str) {
        let built = proc::root().join("target/wasm32-unknown-unknown/web");
        match &self.example {
            Some(example) => (built.join("examples").join(format!("{example}.wasm")), example),
            None => (built.join(format!("{}.wasm", self.package)), &self.package),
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
    if args.package == GAME && args.example.is_none() {
        let root = proc::root();
        site::furnish(&root, &root.join(&args.out))?;
    }
    Ok(())
}

/// The long part of [`build`]: everything that rustc does. Nothing outside of `target/` changes.
pub fn compile(args: &Args, backend: &str) -> Result<()> {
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
    if let Some(example) = &args.example {
        cargo.args(["--example", example]);
    }
    if !features.is_empty() {
        cargo.args(["--features", &features.join(",")]);
    }
    proc::run(&mut cargo)
}

/// Builds one bundle and returns the size of its WebAssembly file. Leaves the bundle alone if it is up to date.
pub fn build(args: &Args, backend: &str) -> Result<u64> {
    compile(args, backend)?;
    let root = proc::root();
    let (input, name) = args.program();
    let out = root.join(&args.out).join(backend);
    let wasm = out.join(format!("{name}_bg.wasm"));
    let care = args.care();
    let optimiser = optimiser(care);
    // Says what the bundle was made from. Hidden files are neither served nor packed.
    let stamp = root.join(&args.out).join(format!(".{backend}"));
    let made_from = describe(&input, care, optimiser.as_deref())?;
    if !wasm.exists() || std::fs::read_to_string(&stamp).ok().as_ref() != Some(&made_from) {
        // Nothing old may stay beside the new bundle, above all no compressed copy.
        if out.exists() {
            std::fs::remove_dir_all(&out).with_context(|| format!("remove {}", out.display()))?;
        }
        files::create_folder(&out)?;
        let mut bind = proc::myself()?;
        let is_nameless = care != Care::Plain;
        bind.arg("bind").arg(&input).arg(&out);
        proc::run(bind.args(is_nameless.then_some("--nameless")))?;
        let is_complete = optimiser.is_none() || optimise(&wasm);
        if is_nameless {
            anonymous::hide_account(&wasm)?;
            check(&wasm)?;
            compress(&out)?;
        }
        // Without its stamp the bundle works, and the next build tries again.
        if is_complete {
            files::write(&stamp, &made_from)?;
        }
    }
    Ok(std::fs::metadata(&wasm)
        .with_context(|| wasm.display().to_string())?
        .len())
}

/// Tells one build of the program from the next one.
fn describe(input: &Path, care: Care, optimiser: Option<&str>) -> Result<String> {
    let about = std::fs::metadata(input).with_context(|| input.display().to_string())?;
    let (name, size, time) = (input.display(), about.len(), about.modified()?);
    let optimiser = optimiser.unwrap_or("no wasm-opt");
    Ok(format!("{name}\n{size} bytes\n{time:?}\n{care:?}\n{optimiser}\n"))
}

/// wasm-bindgen as a process of its own. It takes more than 3 GB for the game, and the system gets them back only when the process
/// ends, while `cargo xtask play` goes on as long as somebody plays.
#[derive(clap::Args)]
pub struct Bind {
    input: PathBuf,
    out: PathBuf,
    #[arg(long)]
    nameless: bool,
}

impl Bind {
    pub fn run(&self) -> Result<()> {
        bind(&self.input, &self.out, self.nameless).with_context(|| format!("wasm-bindgen on {}", self.input.display()))
    }
}

/// Turns a compiled program into a module and its JavaScript glue, both named after the program.
fn bind(input: &Path, out: &Path, is_nameless: bool) -> Result<()> {
    let name = input.file_stem().context("a file name")?.to_string_lossy();
    let wasm = without_unused_references(std::fs::read(input)?);
    Bindgen::new()
        .input_bytes(&name, wasm)
        .web(true)?
        .typescript(false)
        .remove_name_section(is_nameless)
        .remove_producers_section(is_nameless)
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

/// Name and version of the installed wasm-opt, if this bundle needs it.
fn optimiser(care: Care) -> Option<String> {
    if care != Care::Best {
        return None;
    }
    let answer = Command::new("wasm-opt").arg("--version").output();
    let Ok(answer) = answer.map_err(|error| {
        println!("warning: wasm-opt cannot be started ({error}). The game works without it, a little slower");
    }) else {
        return None;
    };
    Some(format!("{} {OPTIMISE}", String::from_utf8_lossy(&answer.stdout).trim()))
}

/// Makes the program a sixth smaller and somewhat faster. An old wasm-opt may not know everything that rustc uses, and the game runs without.
fn optimise(wasm: &Path) -> bool {
    println!("wasm-opt improves the bundle: a few minutes");
    let result = Command::new("wasm-opt")
        .args([OPTIMISE, "-o"])
        .arg(wasm)
        .arg(wasm)
        .status();
    match result {
        Ok(status) if status.success() => return true,
        Ok(status) => println!("warning: wasm-opt failed with {status}. The game works without it, a little slower"),
        Err(error) => println!("warning: wasm-opt cannot be started ({error})"),
    }
    false
}

/// A browser refuses the whole program for one instruction that it does not know. The oldest ones that we promise know WebAssembly 2.0 and
/// nothing more (Safari 16.4, web/boot.js).
fn check(wasm: &Path) -> Result<()> {
    let program = std::fs::read(wasm)?;
    let mut validator = Validator::new_with_features(WasmFeatures::WASM2);
    validator
        .validate_all(&program)
        .with_context(|| format!("Safari 16.4 would refuse {}", wasm.display()))?;
    Ok(())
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

    /// With all features switched on, wasm-opt wrote two instructions that Safari knows since 18.2.
    #[test]
    fn a_program_for_new_browsers_only_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let wasm = folder.path().join("game_bg.wasm");
        // `ref.null extern` came with WebAssembly 2.0, `ref.null noextern` with garbage collection.
        for (kind, is_known) in [(b'\x6f', true), (b'\x72', false)] {
            let function = [b"\x0a\x07\x01\x05\0\xd0", &[kind][..], b"\x1a\x0b"].concat();
            let program = [b"\0asm\x01\0\0\0\x01\x04\x01\x60\0\0\x03\x02\x01\0", &function[..]].concat();
            std::fs::write(&wasm, program).unwrap();
            assert_eq!(check(&wasm).is_ok(), is_known, "{:?}", check(&wasm));
        }
    }

    #[test]
    fn a_new_build_and_another_kind_of_bundle_are_noticed() {
        let folder = tempfile::tempdir().unwrap();
        let input = folder.path().join("shell.wasm");
        std::fs::write(&input, "one").unwrap();
        let first = describe(&input, Care::Best, None).unwrap();
        assert_eq!(first, describe(&input, Care::Best, None).unwrap());
        assert_ne!(first, describe(&input, Care::Packed, None).unwrap());
        let optimised = describe(&input, Care::Best, Some("wasm-opt version 123")).unwrap();
        assert_ne!(first, optimised, "somebody has installed wasm-opt meanwhile");
        std::fs::write(&input, "two and more").unwrap();
        assert_ne!(first, describe(&input, Care::Best, None).unwrap());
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
