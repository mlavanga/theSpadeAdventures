//! The folder that a browser loads the game from: the page of `web/`, the bundle and the assets.

use std::path::Path;

use anyhow::{Result, bail};

use crate::{files, licences, proc, web};

/// Where the finished folder lies.
pub const FOLDER: &str = "dist/web";
/// Raw material from which `assets/` was made. The game never loads it, and a fresh clone does not have it.
const RAW: [&str; 1] = ["vendor"];

/// Builds the bundle if it is out of date and puts everything together in the folder `args.out`.
pub fn build(args: &web::Args) -> Result<()> {
    let root = proc::root();
    let bytes = web::build(args, "gl")?;
    let folder = root.join(&args.out);
    furnish(&root, &folder)?;
    let texts = folder.join("licenze");
    files::create_folder(&texts)?;
    licences::write_for_page(&texts.join("librerie.txt"))?;
    println!("{}: {:.0} MB of WebAssembly", folder.display(), bytes as f64 / 1e6);
    Ok(())
}

/// Puts everything into the folder that is not built.
pub fn furnish(root: &Path, folder: &Path) -> Result<()> {
    let page = root.join("web");
    if !page.join("index.html").exists() {
        bail!("{} has no index.html", page.display());
    }
    files::copy_folder(&page, folder, &[])?;
    copy_assets(root, &folder.join("assets"))
}

/// Everything that the game loads while it runs.
pub fn copy_assets(root: &Path, to: &Path) -> Result<()> {
    files::replace_folder(&root.join("assets"), to, &RAW)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_and_the_assets_lie_beside_the_bundle() {
        let folder = tempfile::tempdir().unwrap();
        let (root, out) = (folder.path(), folder.path().join("dist/web"));
        assert!(furnish(root, &out).is_err(), "there is no page");
        for file in [
            "web/index.html",
            "assets/characters/ambra.glb",
            "assets/vendor/raw.zip",
            "dist/web/gl/game.js",
        ] {
            let file = root.join(file);
            files::create_folder(file.parent().unwrap()).unwrap();
            files::write(&file, "x").unwrap();
        }
        furnish(root, &out).unwrap();
        for file in ["index.html", "assets/characters/ambra.glb", "gl/game.js"] {
            assert!(out.join(file).exists(), "{file} is missing");
        }
        assert!(!out.join("assets/vendor").exists());
    }
}
