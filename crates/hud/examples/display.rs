//! Pictures of the display during the game: `cargo run -p ts_hud --example display -- [folder] [width] [height] [density]`, by default
//! 1280 x 720 in `artifacts/full/A8`. First every hint in the order of a first game, then the village and its quests, a fight, a wound and a
//! fall. With a density, such as `915 412 2.6` for a phone, it is the display for fingers, and there are fewer pictures. Last comes the fight with
//! a lord; `lord` behind the density (0 for keys) takes only that one.
//!
//! Beside the name of every picture stands how many draw calls the display needs, and for fingers how many it would need with keys at the
//! same moment.
//!
//! The forest is the practice course, and capsules stand in for the hero, for Mirta and for an enemy.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::ecs::component::Mutable;
use bevy::prelude::*;
use bevy::render::render_phase::{PhaseItem, ViewSortedRenderPhases};
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::ui_render::TransparentUi;
use ts_collision::{Ground, Shape};
use ts_contracts::{
    Act, AppState, Banner, Body, BossFight, Course, Deed, Does, Enemy, Energy, Fingers, FrameInput, Game, Harm, Hero,
    Landmark, Life, MainAction, MainCamera, Means, Person, Realm, Recharge, Saving, Stage, Strike, TOUCH_DESIGN,
    Target, Vines, Way, Wound,
};
use ts_core::{Control, EnemyKind, Errand, HeroId, PersonId, Progress};
use ts_hud::HudPlugin;
use ts_i18n::{Key, key, text};

/// What the camera draws on. A screenshot has to name it with its density, or it finds nothing and stays black.
#[derive(Resource, Clone)]
struct Canvas(RenderTarget);

/// Draw calls of the display in the last picture.
static CALLS: AtomicUsize = AtomicUsize::new(0);

fn count(phases: Res<ViewSortedRenderPhases<TransparentUi>>) {
    let items = phases.values().flat_map(|phase| phase.items.values());
    let calls = items.filter(|item| !item.batch_range().is_empty()).count();
    CALLS.store(calls, Ordering::Relaxed);
}

/// From the hero to the camera, and to what it looks at.
const EYE: Vec3 = Vec3::new(1.2, 2.6, 5.5);
const AHEAD: Vec3 = Vec3::new(0.0, 1.7, 0.0);

struct Show {
    stage: Stage,
    folder: PathBuf,
    hero: Entity,
    enemy: Entity,
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments.next().unwrap_or("artifacts/full/A8".into());
    let mut number = |or: f32| arguments.next().and_then(|text| text.parse().ok()).unwrap_or(or);
    let size = Vec2::new(number(1280.0), number(720.0));
    let density = number(0.0);
    let is_only_the_lord = std::env::args().next_back().is_some_and(|last| last == "lord");
    let is_touch = density > 0.0;
    let mut stage = Stage::new(|app| {
        app.add_plugins((Course(HeroId::Ambra), HudPlugin))
            .add_systems(OnEnter(AppState::InGame), people);
        let scale_factor = if is_touch { density } else { 1.0 };
        let pixels = (size * scale_factor).round().as_uvec2();
        let image = Image::new_target_texture(pixels.x, pixels.y, TextureFormat::Rgba8UnormSrgb, None);
        let handle = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        let canvas = Canvas(RenderTarget::Image(ImageRenderTarget { handle, scale_factor }));
        app.insert_resource(canvas.clone());
        // The game does this in `ts_ui`.
        app.insert_resource(UiScale(if is_touch {
            (size / TOUCH_DESIGN).min_element().clamp(0.8, 1.6)
        } else {
            (size / Vec2::new(1280.0, 720.0)).min_element()
        }));
        if is_touch {
            app.insert_resource(Means::Touch);
        }
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(
                Render,
                count
                    .after(RenderSystems::PrepareBindGroups)
                    .before(RenderSystems::Cleanup),
            );
        }
        app.world_mut().spawn((
            MainCamera,
            Camera3d::default(),
            canvas.0,
            IsDefaultUiCamera,
            Transform::default(),
        ));
    });
    stage.play(0.1);
    let world = stage.world();
    let hero = world.query_filtered::<Entity, With<Hero>>().single(world);
    let enemy = world.query_filtered::<Entity, With<Enemy>>().single(world);
    let mut show = Show {
        stage,
        folder: folder.into(),
        hero: hero.expect("there is a hero"),
        enemy: enemy.expect("there is an enemy"),
    };
    if is_only_the_lord {
        // The notes of the first minutes come and go.
        show.stage.play(6.0);
    } else if is_touch {
        show.fingers(size);
    } else {
        show.first_minutes();
        show.village();
        show.fight();
    }
    show.lord(size);
}

/// A quest at one of its tasks.
fn errand(name: &str, step: u8, count: u32) -> Errand {
    Errand {
        name: name.into(),
        step,
        count,
    }
}

impl Show {
    /// What a phone or a tablet of this size shows: a hint, at rest, at a ladder, on a vine, in front of a person, and in a fight.
    fn fingers(&mut self, size: Vec2) {
        let world = self.stage.world();
        let start = world.resource::<Realm>().places.start;
        let vines = world.resource::<Vines>().0.clone();
        let ladder = vines.iter().position(|vine| vine.is_ladder).expect("there is a ladder");
        self.stand(start, 1.8);
        self.hint("1-hint-run", key!("tocca-corri"));
        for _ in 0..40 {
            self.of_hero(|body: &mut Body| body.mover.feet.x -= 0.1);
            self.stage.play(1.0 / 60.0);
        }
        self.game(|game| {
            game.sap = 3;
            game.errands = vec![errand("passi", Errand::DONE, 0), errand("rami", 0, 0)];
            game.follows = Some("rami".into());
        });
        self.stage.play(5.0);
        self.picture("2-at-rest");

        *self.stage.world().resource_mut::<MainAction>() = MainAction::Grab(ladder);
        self.stand(vines[ladder].tip + Vec3::new(-0.6, -0.4, 6.0), 1.6);
        self.hint("3-ladder", key!("tocca-scala"));
        self.of_hero(|way: &mut Way| *way = Way::Climb(4, 4.0));
        self.stage.play(0.3);
        self.of_hero(|way: &mut Way| *way = Way::Free);
        *self.stage.world().resource_mut::<MainAction>() = MainAction::Grab(2);
        self.stand(Vec3::new(-2.0, 10.0, -36.0 - 2.4), 1.8);
        self.hint("4-vine", key!("tocca-liana"));
        self.of_hero(|way: &mut Way| *way = Way::Vine(2));
        *self.stage.world().resource_mut::<MainAction>() = MainAction::LetGo;
        self.stand(vines[2].tip - Vec3::Y * 2.0, 1.6);
        self.hint("5-let-go", key!("tocca-lascia"));
        self.of_hero(|way: &mut Way| *way = Way::Free);
        *self.stage.world().resource_mut::<MainAction>() = MainAction::Talk(PersonId::Mirta);
        self.stand(start, 2.0);
        self.hint("6-person", key!("tocca-parla"));

        // One thumb runs, the other one is on the dodge, and the first power recharges.
        self.meet();
        let (hero, enemy) = (self.hero, self.enemy);
        let world = self.stage.world();
        *world.resource_mut::<MainAction>() = MainAction::Attack;
        *world.resource_mut::<Target>() = Target(Some(enemy));
        let middle = size * Vec2::new(0.16, 0.70);
        *world.resource_mut::<Fingers>() = Fingers {
            stick: Some([middle, middle + Vec2::new(26.0, -30.0)]),
            pads: vec![Control::Schiva],
        };
        world.entity_mut(enemy).insert(Life { now: 41.0, full: 60.0 });
        world.entity_mut(hero).insert((
            Life { now: 58.0, full: 100.0 },
            Energy { now: 34.0, full: 100.0 },
            Recharge {
                left: [7.4, 0.0],
                whole: [12.0, 8.0],
            },
        ));
        self.stage.play(1.4);
        self.picture("7-fight");

        // As much at once as ever: a long word, two notes, saving, and the energy is gone.
        let world = self.stage.world();
        *world.resource_mut::<Fingers>() = Fingers::default();
        *world.resource_mut::<Target>() = Target(None);
        *world.resource_mut::<MainAction>() = MainAction::Rekindle;
        *world.resource_mut::<Saving>() = Saving::Busy;
        world.write_message(Banner { text: "avviso-livello" });
        world.write_message(Banner { text: "storia-cuore" });
        world.entity_mut(hero).insert(Energy { now: 3.0, full: 100.0 });
        self.stage.play(1.2);
        self.picture("8-busy");

        // The goal lies behind him at the left, so its marker stands at the end of the compass.
        let world = self.stage.world();
        *world.resource_mut::<Saving>() = Saving::Idle;
        *world.resource_mut::<MainAction>() = MainAction::Attack;
        let mut cameras = world.query_filtered::<&mut Transform, With<MainCamera>>();
        for mut camera in cameras.iter_mut(world) {
            camera.rotate_y(-2.2);
        }
        self.stage.play(6.0);
        self.picture("9-goal-behind");
    }

    /// The fight with a lord: he stands up, is struck, calls for help, and is nearly done. By then the powers have grown twice. The camera
    /// stands farther away.
    fn lord(&mut self, size: Vec2) {
        let shape = Shape {
            radius: 1.5,
            height: 5.2,
            ..Shape::HERO
        };
        let world = self.stage.world();
        let start = world.resource::<Realm>().places.start;
        let kind = EnemyKind::ColossoDisboscatore;
        let looks = capsule(world, Color::srgb(0.25, 0.27, 0.25), 1.3, 2.6);
        let life = Life {
            now: 1800.0,
            full: 1800.0,
        };
        let body = Body::new(shape, start + Vec3::new(0.8, 0.0, -5.5), 0.0);
        let lord = world
            .spawn((Enemy { kind }, Act::default(), life, body, children![looks]))
            .id();
        let (hero, helper) = (self.hero, self.enemy);
        world.entity_mut(hero).insert((
            Life { now: 87.0, full: 100.0 },
            Energy { now: 80.0, full: 100.0 },
            Recharge::default(),
        ));
        *world.resource_mut::<Saving>() = Saving::Idle;
        *world.resource_mut::<Fingers>() = Fingers::default();
        *world.resource_mut::<MainAction>() = MainAction::Attack;
        *world.resource_mut::<Target>() = Target(Some(lord));
        self.game(|game| {
            game.level = 5;
            game.sap = 3;
            game.errands = vec![errand("passi", Errand::DONE, 0), errand("rami", 0, 0)];
        });
        self.stand(start, 3.0);
        let world = self.stage.world();
        let mut cameras = world.query_filtered::<&mut Transform, With<MainCamera>>();
        for mut camera in cameras.iter_mut(world) {
            *camera = Transform::from_translation(start + 1.35 * EYE).looking_at(start + AHEAD, Vec3::Y);
        }
        *world.resource_mut::<BossFight>() = BossFight(Some(lord));
        world.write_message(Banner {
            text: "capo-colosso_disboscatore-inizio",
        });
        self.stage.play(1.4);
        self.of_the_fight("70-lord-rises", lord);

        // A series of blows, while a thumb runs and the first power recharges.
        let world = self.stage.world();
        if *world.resource::<Means>() == Means::Touch {
            let middle = size * Vec2::new(0.16, 0.70);
            *world.resource_mut::<Fingers>() = Fingers {
                stick: Some([middle, middle + Vec2::new(26.0, -30.0)]),
                pads: vec![Control::Azione],
            };
        }
        world.entity_mut(hero).insert(Recharge {
            left: [7.4, 0.0],
            whole: [12.0, 8.0],
        });
        self.stage.play(4.0);
        let mut lives = [1500.0, 1430.0, 1360.0].into_iter();
        let mut strike = |show: &mut Self, seconds: f32| {
            let now = lives.next().expect("three blows");
            show.stage.world().entity_mut(lord).insert(Life { now, full: 1800.0 });
            show.stage.play(seconds);
        };
        strike(self, 2.5);
        strike(self, 0.3);
        strike(self, 0.2);
        self.of_the_fight("71-lord-struck", lord);

        // In his second part he has called for help, and the hero turns to that one. At level 10 both powers are at their best.
        self.game(|game| game.level = 10);
        let world = self.stage.world();
        *world.resource_mut::<Fingers>() = Fingers::default();
        world.entity_mut(lord).insert(Life {
            now: 900.0,
            full: 1800.0,
        });
        world.entity_mut(helper).insert(Life { now: 41.0, full: 60.0 });
        let place = start + Vec3::new(-3.0, 0.0, -2.5);
        world.get_mut::<Body>(helper).expect("it has one").teleport(place, 0.0);
        *world.resource_mut::<Target>() = Target(Some(helper));
        self.stage.play(4.0);
        self.of_the_fight("72-lord-helper", lord);

        // The last part, and the hero is weak: he is told to drink.
        let world = self.stage.world();
        world.entity_mut(lord).insert(Life {
            now: 260.0,
            full: 1800.0,
        });
        *world.resource_mut::<Target>() = Target(Some(lord));
        world
            .get_mut::<Body>(helper)
            .expect("it has one")
            .teleport(start + Vec3::X * 60.0, 0.0);
        world.entity_mut(hero).insert(Life { now: 24.0, full: 100.0 });
        self.stage.play(3.0);
        self.of_the_fight("73-lord-last-part", lord);

        // He has fallen.
        let world = self.stage.world();
        world.entity_mut(lord).despawn();
        *world.resource_mut::<BossFight>() = BossFight(None);
        *world.resource_mut::<Target>() = Target(None);
        world.write_message(Banner {
            text: "capo-colosso_disboscatore-fine",
        });
        // His last words wait until the fight is over.
        self.stage.play(2.4);
        self.picture("74-lord-gone");
    }

    /// A picture, and what the same moment costs with the small bar instead of that of the lord.
    fn of_the_fight(&mut self, name: &str, lord: Entity) {
        self.picture(name);
        let mut calls = |fight: Option<Entity>| {
            *self.stage.world().resource_mut::<BossFight>() = BossFight(fight);
            self.stage.play(0.1);
            CALLS.load(Ordering::Relaxed)
        };
        let (without, with) = (calls(None), calls(Some(lord)));
        println!("    {without} without the bar of the lord, {with} with it");
        self.stage.play(1.0);
    }

    /// Every hint, as soon as it is needed.
    fn first_minutes(&mut self) {
        let world = self.stage.world();
        let start = world.resource::<Realm>().places.start;
        let altar = world.resource::<Realm>().places.altars[0];
        let vines = world.resource::<Vines>().0.clone();
        let index = vines.iter().position(|vine| vine.is_ladder);
        let index = index.expect("there is a ladder");
        let ladder = vines[index];
        world.write_message(Banner { text: "storia-inizio" });
        self.stand(start, 1.8);
        self.hint("40-hint-run", key!("impara-corri"));
        for _ in 0..40 {
            self.of_hero(|body: &mut Body| body.mover.feet.x -= 0.1);
            self.stage.play(1.0 / 60.0);
        }
        self.stand(ladder.tip + Vec3::new(-0.6, -0.4, 6.0), 1.6);
        *self.stage.world().resource_mut::<MainAction>() = MainAction::Grab(index);
        self.stage.play(0.1);
        self.hint("41-hint-climb", key!("impara-scala"));
        self.of_hero(|way: &mut Way| *way = Way::Climb(4, 4.0));
        self.stage.play(0.3);
        self.of_hero(|way: &mut Way| *way = Way::Free);
        // The first goal lies on the last platform: as high as this one, and higher than the ground.
        self.stand(ladder.anchor + Vec3::new(0.0, -2.0, 0.6), 1.0);
        self.picture("52-at-the-top");
        self.stand(Vec3::new(-2.0, 10.0, -36.0 - 2.4), 1.6);
        self.hint("42-hint-grab", key!("impara-liana"));
        self.of_hero(|way: &mut Way| *way = Way::Vine(2));
        *self.stage.world().resource_mut::<MainAction>() = MainAction::LetGo;
        self.stand(vines[2].tip - Vec3::Y * 2.0, 1.6);
        self.hint("43-hint-let-go", key!("impara-lascia"));
        self.of_hero(|way: &mut Way| *way = Way::Free);
        // He lands. Whoever goes from vine to vine in flight does not need the next hint.
        let floor = Ground {
            normal: Vec3::Y,
            capsule: None,
        };
        self.of_hero(|body: &mut Body| body.mover.ground = Some(floor));
        self.stage.play(0.5);
        self.of_hero(|body: &mut Body| body.mover.ground = None);
        self.of_hero(|way: &mut Way| *way = Way::Vine(2));
        self.stage.play(1.6);
        self.hint("44-hint-catch", key!("impara-ancora"));
        self.of_hero(|way: &mut Way| *way = Way::Free);
        self.stage.play(0.1);
        self.of_hero(|way: &mut Way| *way = Way::Vine(2));
        self.stage.play(0.5);
        self.of_hero(|way: &mut Way| *way = Way::Free);
        *self.stage.world().resource_mut::<MainAction>() = MainAction::Attack;
        // By now the story has named the task.
        self.stand(Vec3::new(30.0, 0.0, 20.0), 6.0);
        self.hint("49-hint-goal", key!("impara-meta"));
        self.stage.play(9.0);
        self.stand(altar + Vec3::new(-6.0, 0.0, 4.0), 1.6);
        self.hint("50-hint-altar", key!("impara-altare"));
        self.stand(altar, 0.5);
        // The camera looks ahead, and the goal lies behind.
        self.stand(Vec3::new(50.0, 0.0, -95.0), 1.6);
        self.hint("51-hint-look", key!("impara-visuale"));
        let turn = FrameInput {
            orbit: Vec2::X,
            ..default()
        };
        *self.stage.world().resource_mut::<FrameInput>() = turn;
        self.stage.play(0.1);
        *self.stage.world().resource_mut::<FrameInput>() = default();

        self.stand(start, 0.1);
        self.meet();
        *self.stage.world().resource_mut::<Target>() = Target(Some(self.enemy));
        self.stage.play(0.8);
        self.hint("45-hint-strike", key!("impara-attacca"));
        self.act(self.hero, Deed::Attack(0), 1.3);
        self.picture("47-hint-power-1");
        self.act(self.hero, Deed::Cast(0), 1.3);
        self.picture("48-hint-power-2");
        self.act(self.hero, Deed::Cast(1), 0.3);
        self.act(self.enemy, Deed::Windup, 1.0);
        self.hint("46-hint-dodge", key!("impara-schiva"));
        self.act(self.hero, Deed::Dodge, 0.5);
        *self.stage.world().resource_mut::<Target>() = Target(None);
    }

    /// Somebody to talk to, the lesson, a quest from its beginning to its gift, and Linfa.
    fn village(&mut self) {
        let world = self.stage.world();
        let mut realm = world.resource_mut::<Realm>();
        realm.places.landmarks.push(Landmark {
            name: "luogo-tana",
            center: Vec3::new(-40.0, 0.0, -110.0),
            radius: 25.0,
        });
        let start = realm.places.start;
        // The one that he has left last, so the quest has counted it.
        let vine = world.resource::<Vines>().0[2];
        // The enemy has gone.
        let mut body = world.get_mut::<Body>(self.enemy).expect("an enemy has a body");
        body.teleport(start + Vec3::new(60.0, 0.0, 20.0), 0.0);
        self.game(|game| {
            // Ambra gives the quest herself, and nobody asks himself for anything.
            game.hero = HeroId::Toro;
            game.sap = 3;
            ts_quests::begin(game);
        });
        self.stand(start, 0.1);
        *self.stage.world().resource_mut::<MainAction>() = MainAction::Talk(PersonId::Mirta);
        self.stage.play(1.6);
        self.hint("60-talk", key!("impara-parla"));
        *self.stage.world().resource_mut::<MainAction>() = MainAction::Attack;
        // He knows how to climb, and is told all the same. The compass leads to the ladder.
        self.game(|game| game.errands = vec![errand("passi", 1, 0)]);
        self.stand(start + Vec3::new(-6.0, 0.0, 6.0), 2.5);
        self.hint("61-lesson", key!("impara-scala"));

        self.game(|game| {
            game.errands = vec![errand("passi", Errand::DONE, 0), errand("rami", 0, 0)];
            game.follows = Some("rami".into());
        });
        self.stage.play(4.5);
        self.game(|game| game.errands[1].count = 1);
        self.picture("62-quest");
        self.game(|game| game.errands[1] = errand("rami", 1, 1));
        self.of_hero(|way: &mut Way| *way = Way::Vine(2));
        *self.stage.world().resource_mut::<MainAction>() = MainAction::LetGo;
        self.stand(vine.tip - Vec3::Y * 2.0, 1.5);
        self.picture("63-chain");
        self.of_hero(|way: &mut Way| *way = Way::Free);
        self.game(|game| {
            game.errands[1] = errand("rami", Errand::DONE, 0);
            game.follows = None;
        });
        *self.stage.world().resource_mut::<MainAction>() = MainAction::Attack;
        self.stand(start, 3.8);
        self.picture("64-gift");
        self.of_hero(|life: &mut Life| life.now = 0.45 * life.full);
        self.stage.play(1.5);
        self.hint("65-linfa", key!("impara-linfa"));
        self.game(|game| game.sap = 0);
        self.of_hero(|life: &mut Life| life.now = life.full);
        self.stage.play(1.0);
        self.picture("66-no-flask-left");
        self.game(|game| {
            game.hero = HeroId::Ambra;
            game.sap = 5;
        });
    }

    fn game(&mut self, change: impl FnOnce(&mut Progress)) {
        change(&mut self.stage.world().resource_mut::<Game>().0);
        self.stage.play(0.1);
    }

    fn fight(&mut self) {
        let (hero, enemy) = (self.hero, self.enemy);
        self.meet();
        let world = self.stage.world();
        *world.resource_mut::<MainAction>() = MainAction::Grab(0);
        let mut game = world.resource_mut::<Game>();
        game.0.level = 3;
        game.0.experience = 90;
        game.0.seeds_found = 0b10;
        *world.resource_mut::<Saving>() = Saving::Busy;
        world.write_message(Banner {
            text: "storia-secondo-seme",
        });
        *world.resource_mut::<Target>() = Target(Some(enemy));
        world.entity_mut(enemy).insert(Life { now: 41.0, full: 60.0 });
        world.entity_mut(hero).insert((
            Life { now: 58.0, full: 100.0 },
            Energy { now: 24.0, full: 100.0 },
            Recharge {
                left: [7.4, 0.0],
                whole: [12.0, 8.0],
            },
            Hero {
                id: HeroId::Ambra,
                held: 1,
            },
        ));
        // The story waits until the fight is over, and the new level is told beside the hero.
        world.write_message(Banner { text: "avviso-livello" });
        self.stage.play(0.5);
        self.picture("31-hud-fight");

        // A blow that takes a fifth of the life, and then only the glow of somebody who has little left.
        let world = self.stage.world();
        *world.resource_mut::<Saving>() = Saving::Idle;
        *world.resource_mut::<MainAction>() = MainAction::Rekindle;
        world.resource_mut::<Game>().0.seeds_found = 0b111;
        world.entity_mut(hero).insert(Life { now: 21.0, full: 100.0 });
        world.write_message(Wound {
            strike: Strike {
                to: hero,
                by: Some(enemy),
                damage: 20.0,
                harm: Harm::Mud,
                at: Vec3::ZERO,
                push: Vec3::ZERO,
                stun: 0.0,
            },
            lost: 20.0,
            is_critical: false,
        });
        world.write_message(Banner {
            text: "storia-terzo-seme",
        });
        self.stage.play(0.05);
        self.picture("32-hud-hurt");
        self.stage.play(1.0);
        self.picture("33-hud-weak");

        // A long fall: the camera is late, and the hero is low on the screen.
        let world = self.stage.world();
        *world.resource_mut::<MainAction>() = MainAction::Attack;
        world.entity_mut(hero).insert(Life { now: 64.0, full: 100.0 });
        let mut cameras = world.query_filtered::<&mut Transform, With<MainCamera>>();
        for mut camera in cameras.iter_mut(world) {
            camera.rotate_local_x(0.24);
        }
        self.stage.play(1.0);
        self.picture("34-hud-low");
    }

    /// Changes something about the hero.
    fn of_hero<C: Component<Mutability = Mutable>>(&mut self, change: impl FnOnce(&mut C)) {
        let mut hero = self.stage.world().entity_mut(self.hero);
        change(&mut hero.get_mut::<C>().expect("a hero has it"));
    }

    /// Puts the hero somewhere, and the camera behind him.
    fn stand(&mut self, place: Vec3, seconds: f32) {
        self.of_hero(|body: &mut Body| body.teleport(place, 0.0));
        let world = self.stage.world();
        let mut cameras = world.query_filtered::<&mut Transform, With<MainCamera>>();
        for mut camera in cameras.iter_mut(world) {
            *camera = Transform::from_translation(place + EYE).looking_at(place + AHEAD, Vec3::Y);
        }
        self.stage.play(seconds);
    }

    /// The enemy steps in front of the hero.
    fn meet(&mut self) {
        let world = self.stage.world();
        let place = world.get::<Body>(self.hero).expect("a hero has a body").mover.feet;
        let mut body = world.get_mut::<Body>(self.enemy).expect("an enemy has a body");
        body.teleport(place + Vec3::new(2.0, 0.0, -5.0), 0.0);
    }

    fn act(&mut self, who: Entity, deed: Deed, seconds: f32) {
        let mut act = self.stage.world().get_mut::<Act>(who).expect("everybody acts");
        act.begin(deed, 0.2);
        self.stage.play(seconds);
    }

    /// A picture of a hint, which has to be the right one.
    fn hint(&mut self, name: &str, words: Key) {
        let world = self.stage.world();
        let mut texts = world.query::<(&Text, &InheritedVisibility)>();
        let seen: Vec<_> = texts.iter(world).filter(|(_, is_seen)| is_seen.get()).collect();
        assert!(seen.iter().any(|(there, _)| there.0 == text(words)), "{name}: {seen:?}");
        self.picture(name);
    }

    fn picture(&mut self, name: &str) {
        let path = Path::new(&self.folder).join(format!("{name}.png"));
        std::fs::create_dir_all(&self.folder).expect("the folder can be created");
        let Canvas(canvas) = self.stage.world().resource::<Canvas>().clone();
        let mut shot = self.stage.world().spawn(Screenshot(canvas));
        let shot = shot.observe(save_to_disk(path.clone())).id();
        self.stage
            .play_until("the picture", |world| world.get_entity(shot).is_err());
        let calls = CALLS.load(Ordering::Relaxed);
        print!("{}: {calls} draw calls", path.display());
        if *self.stage.world().resource::<Means>() == Means::Touch {
            let keys = self.with(Means::Keys);
            println!(", {keys} with keys, {} with fingers again", self.with(Means::Touch));
            assert!(calls <= keys + 6, "the display for fingers costs too much");
        } else {
            println!();
        }
    }

    /// Draw calls after the player has changed to these means.
    fn with(&mut self, means: Means) -> usize {
        *self.stage.world().resource_mut::<Means>() = means;
        self.stage.play(0.1);
        CALLS.load(Ordering::Relaxed)
    }
}

/// Stands in for somebody.
fn capsule(world: &mut World, color: Color, radius: f32, length: f32) -> impl Bundle {
    let mesh = world.resource_mut::<Assets<Mesh>>().add(Capsule3d::new(radius, length));
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(color);
    (
        Mesh3d(mesh),
        MeshMaterial3d(material),
        Transform::from_xyz(0.0, 0.5 * length + radius, 0.0),
    )
}

fn people(
    mut commands: Commands,
    realm: Res<Realm>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut capsule = |color: Color, radius: f32, length: f32| {
        (
            Mesh3d(meshes.add(Capsule3d::new(radius, length))),
            MeshMaterial3d(materials.add(color)),
            Transform::from_xyz(0.0, 0.5 * length + radius, 0.0),
        )
    };
    let life = Life {
        now: 100.0,
        full: 100.0,
    };
    let troll = Shape {
        radius: 0.6,
        height: 2.8,
        ..Shape::HERO
    };
    let start = realm.places.start;
    commands.spawn((
        Hero {
            id: HeroId::Ambra,
            held: 0,
        },
        (Way::default(), Act::default()),
        life,
        Energy {
            now: 100.0,
            full: 100.0,
        },
        Recharge::default(),
        Body::new(Shape::HERO, start, 0.0),
        children![capsule(Color::srgb(0.8, 0.4, 0.1), 0.35, 1.1)],
    ));
    let mirta = Person {
        id: PersonId::Mirta,
        does: Does::default(),
    };
    commands.spawn((
        mirta,
        Transform::from_translation(start + Vec3::new(1.4, 0.0, -2.4)),
        children![capsule(Color::srgb(0.75, 0.75, 0.7), 0.3, 1.0)],
    ));
    // It waits far away until it is needed.
    commands.spawn((
        Enemy {
            kind: EnemyKind::TrollDiFango,
        },
        Act::default(),
        life,
        Body::new(troll, start + Vec3::new(60.0, 0.0, 20.0), 0.0),
        children![capsule(Color::srgb(0.25, 0.2, 0.1), 0.6, 1.6)],
    ));
}
