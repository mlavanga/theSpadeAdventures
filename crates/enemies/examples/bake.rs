//! Makes the bodies of enemies and writes them into the files that the game reads: `cargo run -p ts_enemies --example bake -- [key ...]`.
//!
//! Without a key it makes all that the game knows. A new body needs its arms in `kinds/mod.rs` first.

use std::process::ExitCode;

use ts_core::EnemyKind;
use ts_enemies::{body, kinds};

fn main() -> ExitCode {
    let mut wanted: Vec<String> = std::env::args().skip(1).collect();
    if wanted.is_empty() {
        wanted = kinds::BODIES.iter().map(|kind| kind.key().to_owned()).collect();
    }
    let mut is_well = true;
    for key in &wanted {
        match bake(key) {
            Ok(done) => println!("{done}"),
            Err(why) => {
                eprintln!("{key}: {why}");
                is_well = false;
            }
        }
    }
    if is_well { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn bake(key: &str) -> Result<String, String> {
    let kind = EnemyKind::ALL.iter().find(|kind| kind.key() == key);
    let kind = *kind.ok_or("no enemy has this key")?;
    let model = kinds::model(kind).ok_or("it has no arm in the function `model` of kinds/mod.rs")?;
    let bones = kinds::motion(kind).bones();
    if model.bind.len() != bones {
        return Err(format!(
            "the model has {} bones, but its movements need {bones}",
            model.bind.len()
        ));
    }
    let bytes = body::save(kind, &model).map_err(|why| why.to_string())?;
    Ok(format!(
        "assets/{}: {bytes} bytes, {} triangles, {} points, {bones} bones",
        kinds::file(kind),
        model.shape.triangles.len(),
        model.shape.points.len(),
    ))
}
