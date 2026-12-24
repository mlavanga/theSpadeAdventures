//! Plays the practice course with the hero and the real camera, and takes pictures:
//! `cargo run -p ts_player --example hero -- [folder]`. The default folder is `artifacts/B/hero`.

use bevy::prelude::*;
use ts_contracts::{AppState, Body, Course, Hero, Intent, MainAction, MainCamera, Realm, Stage, Vines, Way};
use ts_core::HeroId;
use ts_player::PlayerPlugin;

/// Engine crates do not depend on each other. An example may look at both.
#[path = "../../camera/src/lib.rs"]
#[allow(dead_code)]
mod camera;

struct Play {
    stage: Stage,
    folder: String,
    shots: u32,
}

fn main() {
    let folder = std::env::args().nth(1).unwrap_or("artifacts/B/hero".into());
    let stage = Stage::new(|app| {
        app.add_plugins((Course(HeroId::Ambra), PlayerPlugin, camera::CameraPlugin))
            .add_systems(Startup, light)
            .add_systems(Update, dress);
    });
    let mut play = Play {
        stage,
        folder,
        shots: 0,
    };
    play.stage.play(1.0);
    play.picture("standing");

    play.click(Vec3::new(5.0, 0.4, -3.0));
    play.stage.play(0.6);
    play.picture("running");
    play.until("the end of the way", |play| play.speed() < 0.01);
    let ladder = play.vine(4) + Vec3::Y;
    play.click(ladder);
    play.until("the ladder", |play| matches!(play.way(), Way::Climb(..)));
    play.stage.play(1.0);
    play.picture("climbing");
    play.until("the platform", |play| play.is_on_ground());
    play.picture("on-the-platform");
    // One click on the vine beyond the trunk
    let vine = play.vine(0) + Vec3::Y;
    play.click(vine);
    play.until("the leap", |play| !play.is_on_ground());
    play.picture("off");
    play.stage.play(0.35);
    play.picture("leaping");
    play.until("a hold", |play| play.way() == Way::Vine(0));
    let next = play.floor(1);
    for name in ["swing-1", "swing-2", "swing-3"] {
        for _ in 0..16 {
            play.aim(next, false);
        }
        play.picture(name);
    }
    while play.action() == MainAction::LetGo && (play.feet() - next).with_y(0.0).length() > 4.3 {
        play.aim(next, false);
    }
    play.press_enter();
    play.stage.play(0.2);
    play.picture("flying");
    play.until("the second platform", |play| play.is_on_ground());
    play.stage.play(0.5);
    play.picture("landed");

    // Behind a trunk, seen from the camera: right in front of it.
    let trunk = {
        let realm = play.stage.world().resource::<Realm>();
        let far = |x: f32, z: f32| Vec2::new(x, z).length() > 15.0;
        let trunks = realm.solids.capsules().iter().skip(5);
        let mut trunks = trunks.filter(|trunk| trunk.radius > 0.9 && far(trunk.segment.a.x, trunk.segment.a.z));
        *trunks.next().expect("the course has thick trunks")
    };
    let foot = trunk.segment.a.with_y(0.0);
    play.put(foot - Vec3::Z * (trunk.radius + 0.5), 0.0);
    play.stage.play(0.05);
    play.picture("trunk-at-once");
    play.stage.play(1.5);
    play.picture("trunk-after-a-moment");
    play.put(foot + Vec3::new(trunk.radius + 1.0, 0.0, 3.0), 0.0);
    for _ in 0..70 {
        play.go(Vec3::new(-0.35, 0.0, -1.0));
    }
    play.picture("around-a-trunk");

    for (state, seconds, name) in [
        (AppState::Title, 0.5, "title-1"),
        (AppState::MainMenu, 9.0, "title-2"),
        (AppState::CharacterSelect, 0.1, "choice"),
    ] {
        play.stage.world().resource_mut::<NextState<AppState>>().set(state);
        play.stage.play(seconds);
        play.picture(name);
    }
}

impl Play {
    fn picture(&mut self, name: &str) {
        self.shots += 1;
        let path = format!("{}/{:02}-{name}.png", self.folder, self.shots);
        self.stage.picture(&path);
        let feet = self.feet();
        println!("{path}: hero at {feet:.1}, {:.1} m/s", self.speed());
    }

    fn until(&mut self, what: &str, mut has_happened: impl FnMut(&mut Self) -> bool) {
        for _ in 0..900 {
            self.stage.play(1.0 / 60.0);
            if has_happened(self) {
                return;
            }
        }
        panic!("waited in vain for: {what}, at {:?} {:?}", self.feet(), self.way());
    }

    fn hero<T: Component + Clone>(&mut self) -> Option<T> {
        let world = self.stage.world();
        world.query_filtered::<&T, With<Hero>>().single(world).ok().cloned()
    }

    fn feet(&mut self) -> Vec3 {
        self.hero::<Body>().map_or(Vec3::ZERO, |body| body.mover.feet)
    }

    fn speed(&mut self) -> f32 {
        self.hero::<Body>().map_or(0.0, |body| body.mover.velocity.length())
    }

    fn is_on_ground(&mut self) -> bool {
        self.hero::<Body>().is_some_and(|body| body.mover.ground.is_some())
    }

    fn way(&mut self) -> Way {
        self.hero().unwrap_or_default()
    }

    fn action(&mut self) -> MainAction {
        *self.stage.world().resource()
    }

    fn vine(&mut self, index: usize) -> Vec3 {
        self.stage.world().resource::<Vines>().0[index].tip
    }

    fn floor(&mut self, index: usize) -> Vec3 {
        self.stage.world().resource::<Realm>().solids.floors()[index].center
    }

    fn put(&mut self, feet: Vec3, yaw: f32) {
        let world = self.stage.world();
        let feet = feet.with_y(world.resource::<Realm>().solids.ground(feet.x, feet.z) + 0.02);
        for mut body in world.query_filtered::<&mut Body, With<Hero>>().iter_mut(world) {
            body.teleport(feet, yaw);
        }
    }

    fn step(&mut self, intent: Intent) {
        self.stage.world().insert_resource(intent);
        self.stage.play(1.0 / 60.0);
        self.stage.world().insert_resource(Intent::default());
    }

    fn press_enter(&mut self) {
        println!("  Enter does {:?}", self.action());
        self.step(Intent {
            main: true,
            ..default()
        });
    }

    fn go(&mut self, way: Vec3) {
        self.step(Intent {
            go: way.normalize(),
            ..default()
        });
    }

    /// The pointer where the player sees this place.
    fn aim(&mut self, at: Vec3, click: bool) {
        let world = self.stage.world();
        let eye = world.query_filtered::<&Transform, With<MainCamera>>().single(world);
        let eye = eye.expect("there is a camera").translation;
        let pointer = Dir3::new(at - eye).ok().map(|direction| Ray3d::new(eye, direction));
        self.step(Intent {
            pointer,
            click,
            is_held: click,
            ..default()
        });
    }

    fn click(&mut self, at: Vec3) {
        self.aim(at, true);
    }
}

fn light(mut commands: Commands) {
    commands.spawn((
        DirectionalLight {
            illuminance: 9000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(8.0, 20.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(ClearColor(Color::srgb(0.55, 0.68, 0.72)));
}

/// A figure with a face, so that one sees where it looks.
fn dress(
    mut commands: Commands,
    heroes: Query<Entity, Added<Hero>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for hero in &heroes {
        let red = materials.add(Color::srgb(0.8, 0.25, 0.1));
        let skin = materials.add(Color::srgb(0.9, 0.7, 0.55));
        commands.entity(hero).with_children(|parts| {
            let mut part = |mesh: Mesh, paint: &Handle<StandardMaterial>, at: Vec3| {
                parts.spawn((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(paint.clone()),
                    Transform::from_translation(at),
                ));
            };
            part(Capsule3d::new(0.24, 0.55).into(), &red, Vec3::Y * 0.95);
            part(Sphere::new(0.19).into(), &skin, Vec3::Y * 1.62);
            part(Cuboid::new(0.08, 0.08, 0.16).into(), &skin, Vec3::new(0.0, 1.62, -0.22));
            for side in [-0.13, 0.13] {
                part(Capsule3d::new(0.09, 0.5).into(), &skin, Vec3::new(side, 0.35, 0.0));
            }
        });
    }
}
