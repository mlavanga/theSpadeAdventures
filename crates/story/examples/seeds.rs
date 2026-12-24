//! Pictures of the ancient seeds and of the ending: `cargo run -p ts_story --example seeds -- [folder]`, by default `artifacts/B/ui`.

use std::path::Path;

use bevy::prelude::*;
use ts_contracts::{Course, Game, Intent, MainAction, MainCamera, Realm, Stage};
use ts_core::{HeroId, SEEDS};
use ts_story::StoryPlugin;

fn main() {
    let folder = std::env::args().nth(1).unwrap_or("artifacts/B/ui".into());
    let mut stage = Stage::new(|app| {
        app.add_plugins((Course(HeroId::Ambra), StoryPlugin));
        app.world_mut().spawn((MainCamera, Camera3d::default()));
    });
    stage.play(0.5);
    let places = stage.world().resource::<Realm>().places.clone();
    // The first seed lies on a platform. Whoever stands below it looks up.
    let foot = places.seeds[0].with_y(0.0);
    let views = [
        ("40-seed-near", places.seeds[1], 4.0),
        ("41-seed-far", places.seeds[1], 38.0),
        ("44-seed-above", foot, 9.0),
        ("42-heart", places.heart, 16.0),
        ("43-ending", places.heart, 16.0),
    ];
    for (name, place, away) in views {
        if name == "42-heart" {
            stage.world().resource_mut::<Game>().0.seeds_found = (1 << SEEDS) - 1;
        }
        if name == "43-ending" {
            *stage.world().resource_mut::<MainAction>() = MainAction::Rekindle;
            stage.world().resource_mut::<Intent>().main = true;
            stage.play(3.5);
        }
        let eye = place + Vec3::new(0.3 * away, 1.2 + 0.12 * away, away);
        let look = Transform::from_translation(eye).looking_at(place + Vec3::Y * (1.0 + 0.1 * away), Vec3::Y);
        let mut cameras = stage.world().query_filtered::<&mut Transform, With<MainCamera>>();
        for mut camera in cameras.iter_mut(stage.world()) {
            *camera = look;
        }
        stage.play(0.3);
        let path = Path::new(&folder).join(format!("{name}.png"));
        stage.picture(&path);
        println!("{}", path.display());
    }
}
