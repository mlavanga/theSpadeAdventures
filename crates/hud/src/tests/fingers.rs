//! The display for fingers: where its buttons are when the engine has laid them out, what they say, and that nothing of it stays behind.

use std::f32::consts::PI;

// `ts_i18n` looks for words in the code as far as this line.
#[cfg(test)]
use bevy::audio::AudioPlugin;
use bevy::render::RenderPlugin;
use bevy::render::settings::WgpuSettings;
use bevy::text::TextLayoutInfo;
use bevy::ui::UiGlobalTransform;
use bevy::window::{ExitCondition, WindowResolution};
use bevy::winit::WinitPlugin;
use ts_contracts::{Fingers, Means, Pad, TOUCH_DESIGN};
use ts_core::{PowerId, WeaponId};
use ts_i18n::{fill, key};

use super::*;
use crate::caps::Cap;
use crate::look::{Symbol, symbols};
use crate::pads::Pads;

/// Pixels and density: the three screens of the design (740 x 360, 915 x 412 and 1280 x 800), and the phone and the tablet of the owner.
const SCREENS: [(u32, u32, f32); 5] = [
    (2220, 1080, 3.0),
    (2379, 1071, 2.6),
    (2560, 1600, 2.0),
    (3120, 1440, 3.5),
    (3200, 2136, 2.5),
];

/// Logical pixels, which are as long on every screen: the least that a finger hits, between two buttons, to the edge, and how far a thumb gets
/// from the lower right corner.
const FINGER: f32 = 44.0;
const APART: f32 = 8.0;
const EDGE: f32 = 16.0;
const REACH: f32 = 230.0;
/// On a tablet, where the hands hold it further up, the corner that counts is so much higher.
const LIFT: f32 = 60.0;
const HIGH: f32 = 600.0;

/// The game on a screen of glass, laid out as on the device, but drawn by nobody.
pub struct Glass {
    pub test: Test,
    density: f32,
    /// Logical pixels
    size: Vec2,
    scale: f32,
}

impl Glass {
    pub fn new((width, height, density): (u32, u32, f32)) -> Self {
        let window = WindowPlugin {
            primary_window: Some(Window {
                resolution: WindowResolution::new(width, height).with_scale_factor_override(density),
                ..default()
            }),
            exit_condition: ExitCondition::DontExit,
            ..default()
        };
        let render = RenderPlugin {
            render_creation: WgpuSettings {
                backends: None,
                ..default()
            }
            .into(),
            ..default()
        };
        let mut app = App::new();
        app.add_plugins(
            DefaultPlugins
                .set(window)
                .set(render)
                .disable::<WinitPlugin>()
                .disable::<AudioPlugin>()
                .disable::<bevy::log::LogPlugin>(),
        );
        let size = Vec2::new(width as f32, height as f32) / density;
        // As `ts_ui` does it.
        let scale = (size / TOUCH_DESIGN).min_element().clamp(0.8, 1.6);
        app.insert_resource(UiScale(scale));
        let mut test = Test::with(app, HeroId::Ambra, Camera3d::default());
        test.set(Means::Touch);
        Self {
            test,
            density,
            size,
            scale,
        }
    }

    /// Everything of this kind that is seen, in logical pixels.
    pub fn seen<C: Component>(&mut self) -> Vec<(Entity, Rect)> {
        let density = self.density;
        let world = self.test.0.world_mut();
        let mut nodes =
            world.query_filtered::<(Entity, &ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<C>>();
        let seen = nodes
            .iter(world)
            .filter(|(_, node, _, is_visible)| is_visible.get() && node.size.min_element() > 0.0);
        seen.map(|(entity, node, place, _)| {
            let rect = Rect::from_center_size(place.translation, node.size);
            (entity, Rect::from_corners(rect.min / density, rect.max / density))
        })
        .collect()
    }

    /// Where one part of the display is, if it is seen. In logical pixels.
    fn place(&mut self, part: Entity) -> Option<Rect> {
        let seen = self.seen::<Node>();
        seen.into_iter()
            .find(|(entity, _)| *entity == part)
            .map(|(_, rect)| rect)
    }

    fn pads(&mut self) -> Vec<(Control, Rect)> {
        let pads = self.seen::<Pad>();
        let world = self.test.0.world();
        pads.into_iter()
            .map(|(pad, rect)| (world.get::<Pad>(pad).expect("it is one").0, rect))
            .collect()
    }

    /// The camera of a phone looks through the glass in the middle of a short side. Nobody knows on which one.
    fn holes(&self) -> [Rect; 2] {
        [0.0, self.size.x].map(|x| Rect::from_center_size(Vec2::new(x, 0.5 * self.size.y), Vec2::new(76.0, 34.0)))
    }

    /// As much at once as ever: a fight with a power recharging, a hint, a note, a new level, and saving.
    pub fn busy(&mut self) {
        let test = &mut self.test;
        test.game(|game| {
            game.sap = 3;
            game.level = 12;
            game.errands = vec![errand("rami", 0, 0)];
        });
        test.hero(
            |recharge: &mut Recharge| {
                (recharge.left, recharge.whole) = ([11.4, 7.0], [12.0, 12.0]);
            },
            0.1,
        );
        test.aim(Some(EnemyKind::TrollDiFango));
        test.banner("avviso-livello");
        test.banner("avviso-imboscata");
        test.set(Saving::Busy);
        test.set(MainAction::Rekindle);
        test.play(1.2);
    }
}

/// How far two round things are from each other.
fn between(one: Rect, other: Rect) -> f32 {
    one.center().distance(other.center()) - 0.5 * (one.width() + other.width())
}

/// How far a round thing is from a square one, and less than nothing if it covers a part of it.
fn from_box(round: Rect, square: Rect) -> f32 {
    let nearest = round.center().clamp(square.min, square.max);
    round.center().distance(nearest) - 0.5 * round.width()
}

#[test]
fn every_button_is_large_enough_and_where_the_thumb_gets_to() {
    for screen in SCREENS {
        let mut glass = Glass::new(screen);
        glass.test.game(|game| game.sap = 3);
        let (size, scale) = (glass.size, glass.scale);
        let pads = glass.pads();
        assert_eq!(pads.len(), 9, "{screen:?}: {pads:?}");
        println!("{} x {}, scale {scale:.3}", size.x.round(), size.y.round());
        let lift = if size.y > HIGH { LIFT } else { 0.0 };
        let corner = size - Vec2::Y * lift;
        for (index, (control, rect)) in pads.iter().enumerate() {
            let name = format!("{control:?} on {size}: {rect:?}");
            println!(
                "  {:?}: middle {:.0} from the right, {:.0} from below, size {:.1}",
                control,
                size.x - rect.center().x,
                size.y - rect.center().y,
                rect.width()
            );
            assert!(rect.width() >= FINGER && rect.height() >= FINGER, "{name}");
            let edges = Rect::from_corners(Vec2::splat(EDGE), size - EDGE);
            assert!(edges.contains(rect.min) && edges.contains(rect.max), "{name}");
            for (other, its) in &pads[index + 1..] {
                let apart = between(*rect, *its);
                assert!(apart >= APART, "{name} is {apart} from {other:?}");
            }
            if !matches!(control, Control::Scheda | Control::Mappa | Control::Pausa) {
                let farthest = corner.distance(rect.center()) + 0.5 * rect.width();
                assert!(farthest <= REACH, "{name} is {farthest} away");
            }
        }
        for (control, rect) in pads {
            let is_free = glass.holes().iter().all(|hole| from_box(rect, *hole) > 0.0);
            assert!(is_free, "{control:?} lies on the camera of {size}");
        }
    }
}

#[test]
fn no_word_and_no_bar_lies_below_a_button() {
    for screen in SCREENS {
        let mut glass = Glass::new(screen);
        glass.busy();
        for action in [
            MainAction::Rekindle,
            MainAction::TakeSeed(0),
            MainAction::Talk(PersonId::Mirta),
            MainAction::Attack,
        ] {
            glass.test.set(action);
            glass.test.play(0.3);
            // What the big button does is told beside the hero, not across him.
            let words = glass.test.0.world().resource::<Pads>().words();
            let beside = glass.place(words).map(|words| words.min.x / glass.size.x);
            assert_eq!(beside.is_none(), action == MainAction::Attack);
            assert!(
                beside.is_none_or(|x| x > 0.56),
                "{action:?} on {}: {beside:?}",
                glass.size
            );
            glass.nothing_is_covered(9);
        }
    }
}

/// His name is the longest of all, and his banner comes at the same moment.
#[test]
fn the_bar_of_a_lord_has_its_place_on_every_screen() {
    let screens = SCREENS.map(|screen| (screen, Means::Touch));
    let screens = screens.into_iter().chain([((1280, 720, 1.0), Means::Keys)]);
    for (screen, means) in screens {
        let mut glass = Glass::new(screen);
        if means == Means::Keys {
            glass.test.set(UiScale(1.0));
            glass.test.set(means);
        }
        glass.busy();
        glass.test.play(4.0);
        glass.test.set(Saving::Busy);
        glass.test.rise(EnemyKind::ColossoDisboscatore, 9.0);
        glass.test.banner("capo-colosso_disboscatore-inizio");
        glass.test.play(1.2);
        glass.nothing_is_covered(6);
        let plate = glass.test.0.world().resource::<crate::lord::Plate>();
        let (ground, track) = (plate.ground(), plate.track());
        let (ground, track) = (glass.place(ground), glass.place(track));
        let (ground, track) = (ground.expect("it is there"), track.expect("it is there"));
        let share = track.width() / glass.size.x;
        assert!(share > 0.33, "a wide bar: {share} of {}", glass.size);
        // He is so tall that his head comes near to it.
        let deep = ground.max.y / glass.size.y;
        assert!(deep < 0.17, "{deep} of the height of {}", glass.size);
        assert!((track.center().x - 0.5 * glass.size.x).abs() < 1.0, "{track:?}");
        // No other bar and no word lies on its ground, and none of its own is beside it.
        let own = glass.test.0.world().resource::<crate::lord::Plate>().name();
        let mut others = glass.seen::<Text>();
        others.extend(glass.seen::<crate::vitals::Track>());
        for (entity, rect) in others {
            let words = glass.test.0.world().get::<Text>(entity).map(|text| text.0.clone());
            let is_own = entity == own || rect == track;
            let both = ground.intersect(rect);
            assert!(
                both.is_empty() != is_own || rect.is_empty(),
                "{words:?} at {rect:?} on {ground:?} of {}",
                glass.size
            );
        }
        // The arrow says where he is only if nobody sees it.
        glass.turn_to(EnemyKind::ColossoDisboscatore, 0.0);
        assert_eq!(glass.arrow(), None, "nobody needs an arrow to find him");
        glass.turn_to(EnemyKind::ColossoDisboscatore, PI);
        assert!(glass.arrow().is_some(), "he is behind the hero");
    }
}

/// The line below the compass says how far he still has to go, and the story has two lines of its own to tell.
#[test]
fn the_story_leaves_the_line_of_a_journey_free() {
    let screens = SCREENS.map(|screen| (screen, Means::Touch));
    let screens = screens.into_iter().chain([((1280, 720, 1.0), Means::Keys)]);
    for (screen, means) in screens {
        let mut glass = Glass::new(screen);
        if means == Means::Keys {
            glass.test.set(UiScale(1.0));
            glass.test.set(means);
        }
        glass.test.set(Journey {
            to: Some(course().0.places.heart),
            metres: 363.0,
            ..default()
        });
        glass.test.banner("storia-compito");
        glass.test.play(1.2);
        let line = fill(key!("viaggio-verso"), &[("metri", 365.into())]);
        assert!(glass.test.shows(&line) && glass.test.shows(&text(key!("storia-compito"))));
        glass.nothing_is_covered(4);
    }
}

/// The story makes room for the name of every enemy at whom the hero aims, and came down onto the hint that says how to attack him.
#[test]
fn a_hint_leaves_the_story_free_while_an_enemy_is_there() {
    for screen in SCREENS {
        for says in [key!("storia-primo-seme"), key!("storia-colosso-prima-2")] {
            let mut glass = Glass::new(screen);
            // Too far away for a fight, for whose end the story would wait.
            glass.test.aim_from(11.0, Some(EnemyKind::TrollDiFango));
            glass.test.play(4.0);
            glass.test.banner(says.name());
            for _ in 0..8 {
                glass.test.play(0.25);
                glass.nothing_is_covered(4);
            }
            assert!(glass.test.shows(&text(says)), "{says:?}");
            let (_, hint) = glass.test.hint().expect("somebody new hears how to attack");
            assert_eq!(hint, text(key!("tocca-attacca")).to_string());
        }
    }
}

/// Some quests need a long line, and beside the camera of a phone everything at the left begins farther to the right. In the app the story lay on
/// the end of "Trova i Semi Antichi: 1 su 3".
#[test]
fn the_story_leaves_the_line_of_the_quest_free() {
    let [short, long] = [key!("storia-primo-seme"), key!("storia-colosso-prima-2")];
    for screen in SCREENS {
        let mut glass = Glass::new(screen);
        let (plate, _) = glass.test.0.world().resource::<crate::task::Line>().parts();
        let story = glass.test.0.world().resource::<crate::notes::Board>().story();
        for (quest, camera, says) in [(None, 0.0, long), (None, 30.0, short), (Some("rami"), 30.0, long)] {
            if let Some(quest) = quest {
                glass.test.asks(quest, 1, 0);
            }
            // What came before is forgotten.
            glass.test.set(crate::notes::Notes::default());
            let world = glass.test.0.world_mut();
            world.get_mut::<Node>(plate).expect("it is there").margin.left = px(camera);
            // Both come when he takes a seed.
            glass.test.banner("avviso-livello");
            glass.test.banner(says.name());
            glass.test.play(1.0);
            assert!(glass.test.shows(&text(says)), "{says:?}");
            glass.nothing_is_covered(6);
            let [line, words] = [plate, story].map(|part| glass.place(part).expect("it is there"));
            // Beside it, and as near to the middle as that allows.
            let apart = words.min.x - line.max.x;
            let aside = words.center().x - 0.5 * glass.size.x;
            assert!(apart > 0.0, "{says:?} at {words:?} beside {line:?} on {}", glass.size);
            assert!(
                aside < 1.0 || apart < 14.0 * glass.scale,
                "{aside} aside, {apart} apart"
            );
        }
    }
}

/// It lay on the compass and on the name as soon as the head of the enemy was there.
#[test]
fn the_arrow_of_an_enemy_leaves_the_compass_and_his_name_free() {
    for means in [Means::Keys, Means::Touch] {
        let mut glass = Glass::new((2379, 1071, 2.6));
        glass.test.set(means);
        glass.turn_to(EnemyKind::DroneSegatore, 0.0);
        let compass = glass.test.0.world().resource::<compass::Compass>();
        let (board, target) = (compass.ground(), compass.target());
        let taken = [board, target].map(|part| glass.place(part).expect("it is there"));
        let arrow = glass.arrow().expect("he is far above the hero");
        for rect in taken {
            assert!(rect.intersect(arrow).is_empty(), "{means:?}: {arrow:?} on {rect:?}");
        }
    }
}

/// A new level comes when an enemy falls, just when the next one attacks. The note about it covered the arrow for three seconds.
#[test]
fn the_arrow_of_an_enemy_makes_way_for_the_note_about_a_new_level() {
    for means in [Means::Keys, Means::Touch] {
        for screen in SCREENS {
            let mut glass = Glass::new(screen);
            glass.test.set(means);
            glass.turn_to(EnemyKind::DroneSegatore, 0.0);
            glass.test.banner("avviso-livello");
            glass.test.play(1.0);
            let mut has_moved = false;
            for step in 0..48 {
                glass.turn_to(EnemyKind::DroneSegatore, step as f32 / 48.0 * std::f32::consts::TAU);
                let world = glass.test.0.world();
                let (board, notes) = (
                    world.resource::<crate::notes::Board>(),
                    world.resource::<crate::notes::Notes>(),
                );
                let Some(note) = board.level(notes) else { break };
                let words = glass.place(note).expect("it is there");
                let Some(arrow) = glass.arrow() else { continue };
                let both = words.intersect(arrow);
                // The ground of the note is empty at its left end, and there the arrow turns.
                let is_apart = both.is_empty() || both.width().min(both.height()) < 9.0 * glass.scale;
                assert!(is_apart, "{means:?} on {screen:?}, step {step}: {arrow:?} on {words:?}");
                has_moved |= arrow.max.x > words.min.x && arrow.max.y > words.min.y - 2.0 * arrow.height();
            }
            assert!(has_moved, "{means:?} on {screen:?}: it never came near");
        }
    }
}

/// An ambush comes from where nobody looks. A blow from there had no sign at all, and the wound came from nowhere.
#[test]
fn a_blow_from_outside_the_picture_has_its_star_at_the_edge() {
    for means in [Means::Keys, Means::Touch] {
        for screen in SCREENS {
            let mut glass = Glass::new(screen);
            glass.test.set(means);
            for step in 0..24 {
                let turn = step as f32 / 24.0 * std::f32::consts::TAU;
                glass.turn_to(EnemyKind::DroneSegatore, turn);
                assert_eq!(glass.stars(), [], "he does not strike yet");
                glass.warn();
                let stars = glass.stars();
                // He hangs higher than the picture reaches, so his own star is never seen.
                assert_eq!(stars.len(), 1, "{means:?} on {screen:?}, step {step}");
                let (star, glasses) = (stars[0].center(), Rect::from_corners(Vec2::ZERO, glass.size));
                assert!(glasses.contains(star), "{star} on {glasses:?}");
                let arrow = glass.arrow().expect("nobody sees him").center();
                assert!(
                    star.distance(arrow) < 20.0 * glass.scale,
                    "{star} and {arrow}: both mean him"
                );
                if means == Means::Touch {
                    for (control, pad) in glass.pads() {
                        let apart = pad.center().distance(star) - 0.5 * pad.width();
                        assert!(apart > 0.0, "{control:?} on {screen:?}, step {step}: {star}");
                    }
                }
                glass.calm();
            }
        }
    }
}

/// In plain view he has a star of his own, and a second one would only hide it. A trunk before him hides that one.
#[test]
fn a_blow_from_behind_a_trunk_has_its_star_there() {
    let mut glass = Glass::new(SCREENS[1]);
    glass.turn_to(EnemyKind::DroneSegatore, 0.0);
    let world = glass.test.0.world_mut();
    let mut cameras = world.query_filtered::<&Transform, With<MainCamera>>();
    let camera = cameras.single(world).expect("there is a camera").translation;
    let target = world.resource::<Target>().0.expect("there is one");
    let place = camera + Vec3::new(1.5, -0.6, -12.0);
    let mut enemy = world.entity_mut(target);
    enemy.get_mut::<Transform>().expect("he is somewhere").translation = place;
    enemy.get_mut::<Body>().expect("he has one").teleport(place, 0.0);
    let trunk = |x: f32| {
        let foot = camera + Vec3::new(x, -30.0, -6.0);
        let trunk = ts_collision::Capsule::new(foot, foot + Vec3::Y * 60.0, 0.6);
        ts_collision::Solids::new(400.0, 2, |_, _| -50.0, vec![trunk], vec![])
    };
    world.resource_mut::<Realm>().solids = trunk(-4.0);
    glass.warn();
    assert_eq!(glass.stars(), [], "everybody sees him");
    glass.test.0.world_mut().resource_mut::<Realm>().solids = trunk(0.75);
    glass.test.play(0.05);
    let stars = glass.stars();
    assert_eq!(stars.len(), 1, "nobody sees him");
    let world = glass.test.0.world_mut();
    let mut cameras = world.query_filtered::<(&Camera, &Transform), With<MainCamera>>();
    let (camera, eye) = cameras.single(world).expect("there is a camera");
    let eyes = camera.world_to_viewport(&GlobalTransform::from(*eye), place + Vec3::Y * 0.64);
    let eyes = eyes.expect("he is before it");
    let apart = stars[0].center().distance(eyes);
    assert!(apart < 30.0 * glass.scale, "{:?} and {eyes}", stars[0]);
}

impl Glass {
    /// An enemy of this kind stands before the hero, higher than the picture if he is small, and the camera looks so far beside him.
    fn turn_to(&mut self, kind: EnemyKind, aside: f32) {
        let world = self.test.0.world_mut();
        let mut cameras = world.query_filtered::<&mut Transform, With<MainCamera>>();
        let mut camera = cameras.single_mut(world).expect("there is a camera");
        camera.rotation = Quat::from_rotation_y(aside);
        let is_tall = kind == EnemyKind::ColossoDisboscatore;
        let place = camera.translation
            + if is_tall {
                Vec3::new(0.0, -3.0, -10.0)
            } else {
                Vec3::new(0.0, 5.0, -8.0)
            };
        let shape = Shape {
            radius: 0.5,
            height: if is_tall { 5.2 } else { 0.8 },
            ..Shape::HERO
        };
        let target = world.resource::<Target>().0;
        let target = target.unwrap_or_else(|| world.spawn(Enemy { kind }).id());
        let life = Life { now: 40.0, full: 50.0 };
        world
            .entity_mut(target)
            .insert((life, Transform::from_translation(place), Body::new(shape, place, 0.0)));
        self.test.set(Target(Some(target)));
        self.test.play(0.1);
    }

    /// The enemy at whom the hero aims raises his arm.
    fn warn(&mut self) {
        self.act(Some(Deed::Windup));
    }

    fn calm(&mut self) {
        self.act(None);
    }

    fn act(&mut self, deed: Option<Deed>) {
        let world = self.test.0.world_mut();
        let target = world.resource::<Target>().0.expect("there is one");
        let act = Act {
            deed,
            seconds: 0.4,
            lasts: 0.8,
        };
        world.entity_mut(target).insert(act);
        self.test.play(0.05);
    }

    fn stars(&mut self) -> Vec<Rect> {
        let stars = self.test.0.world().resource::<crate::warnings::Warnings>().stars();
        stars.into_iter().filter_map(|star| self.place(star)).collect()
    }

    fn arrow(&mut self) -> Option<Rect> {
        let pointer = self.test.0.world().resource::<compass::Compass>().pointer();
        self.place(pointer)
    }

    /// Every word and every bar is on the screen, away from its camera, from the buttons and from all other words.
    fn nothing_is_covered(&mut self, least: usize) {
        let numbers = self.test.0.world().resource::<Pads>().numbers();
        let pads = self.pads();
        let mut others = self.seen::<Text>();
        others.retain(|(text, _)| !numbers.contains(text));
        assert!(others.len() >= least, "there is much to read: {}", others.len());
        others.extend(self.seen::<crate::vitals::Track>());
        let world = self.test.0.world();
        for (entity, rect) in &others {
            let words = world.get::<Text>(*entity).map(|text| text.0.clone());
            let inside = Rect::from_corners(Vec2::ZERO, self.size);
            assert!(
                inside.contains(rect.min) && inside.contains(rect.max),
                "{words:?}: {rect:?}"
            );
            let is_free = self.holes().iter().all(|hole| hole.intersect(*rect).is_empty());
            assert!(is_free, "{words:?} lies on the camera of {}", self.size);
            for (control, pad) in &pads {
                let apart = from_box(*pad, *rect);
                assert!(apart > 0.0, "{words:?} lies below {control:?} on {}", self.size);
            }
        }
        // And no word on another one.
        let is_word = |entity: &Entity| world.get::<Text>(*entity).is_some_and(|text| !text.0.is_empty());
        let words: Vec<_> = others.iter().filter(|(entity, _)| is_word(entity)).collect();
        for (index, (one, rect)) in words.iter().enumerate() {
            for (other, its) in &words[index + 1..] {
                let both = rect.intersect(*its);
                let names = [*one, *other].map(|entity| world.get::<Text>(entity).map(|text| text.0.clone()));
                // The letters on the strip of the compass are cut off by its window.
                assert!(
                    both.is_empty() || names.iter().flatten().any(|name| name.len() == 1),
                    "{names:?} on {}",
                    self.size
                );
            }
        }
    }
}

/// It lay beside the life, as bright as the sky behind it.
#[test]
fn the_marker_of_the_compass_stays_on_its_dark_ground_and_away_from_the_life() {
    for screen in SCREENS {
        let mut glass = Glass::new(screen);
        let world = glass.test.0.world_mut();
        world.resource_mut::<GoalAt>().0 = Some(Vec3::ZERO);
        let compass = world.resource::<compass::Compass>();
        let (marker, ground) = (compass.marker(), compass.ground());
        let (mut least, mut most) = (f32::MAX, f32::MIN);
        for step in 0..24 {
            let turn = Quat::from_rotation_y(std::f32::consts::TAU * step as f32 / 24.0);
            let world = glass.test.0.world_mut();
            let mut cameras = world.query_filtered::<&mut Transform, With<MainCamera>>();
            for mut camera in cameras.iter_mut(world) {
                camera.rotation = turn;
            }
            glass.test.play(0.05);
            let place = glass.place(marker).expect("there is a goal");
            (least, most) = (least.min(place.min.x), most.max(place.max.x));
            let ground = glass.place(ground).expect("it has a ground");
            // At its ends the ground is as bright as whatever is behind it. Here it still has two thirds of its darkness.
            let way = (place.center().x - ground.center().x).abs() / (0.5 * ground.width());
            assert!(way < 0.7, "{place:?} on {ground:?}");
            for (_, bar) in glass.seen::<crate::vitals::Track>() {
                let apart = place.min.x - bar.max.x;
                assert!(apart > 30.0, "{apart} from the life on {}", glass.size);
            }
            for (control, pad) in glass.pads() {
                assert!(from_box(pad, place) > 30.0, "{control:?} on {}", glass.size);
            }
        }
        assert!(most - least > 0.2 * glass.size.x, "it goes to both ends");
    }
}

impl Test {
    fn touched() -> Self {
        let mut test = Self::of(HeroId::Ambra);
        test.set(Means::Touch);
        test
    }

    fn pads(&self) -> &Pads {
        self.0.world().resource::<Pads>()
    }

    /// Whether it is seen, as far as visibility decides it.
    fn sees(&self, entity: Entity) -> bool {
        let world = self.0.world();
        let mut next = Some(entity);
        while let Some(entity) = next {
            if world.get::<Visibility>(entity) == Some(&Visibility::Hidden) {
                return false;
            }
            next = world.get::<ChildOf>(entity).map(ChildOf::parent);
        }
        true
    }

    fn picture(&self, control: Control) -> Option<Rect> {
        let picture = self.pads().picture(control);
        self.0.world().get::<ImageNode>(picture).expect("it is a picture").rect
    }

    /// What can be pressed now, and its button.
    fn pressed(&mut self) -> Vec<(Control, Entity)> {
        let world = self.0.world_mut();
        let mut pads = world.query::<(&Pad, Entity)>();
        let all: Vec<_> = pads.iter(world).map(|(pad, entity)| (pad.0, entity)).collect();
        all.into_iter().filter(|(_, pad)| self.sees(*pad)).collect()
    }

    fn pad(&mut self, control: Control) -> Entity {
        let pads = self.pressed();
        let found = pads.iter().find(|(its, _)| *its == control);
        found.unwrap_or_else(|| panic!("no button for {control:?}: {pads:?}")).1
    }

    /// Everything about what is seen of the display.
    fn all(&mut self) -> Vec<String> {
        let world = self.0.world_mut();
        let mut nodes = world.query::<(
            Entity,
            &Node,
            &UiTransform,
            Option<&Text>,
            Option<&TextFont>,
            Option<&TextColor>,
            Option<&ImageNode>,
            &BackgroundColor,
            &BorderColor,
        )>();
        let all: Vec<_> = nodes
            .iter(world)
            .map(|(entity, node, shift, text, font, letters, image, ground, edge)| {
                let size = font.map(|font| font.font_size);
                let image = image.map(|image| (image.rect, image.color));
                let said =
                    format!("{entity} {node:?} {shift:?} {text:?} {size:?} {letters:?} {image:?} {ground:?} {edge:?}");
                (entity, said)
            })
            .collect();
        all.into_iter()
            .filter(|(entity, _)| self.sees(*entity))
            .map(|(_, said)| said)
            .collect()
    }

    /// The letters on every key that is seen.
    fn keys(&mut self) -> Vec<String> {
        let world = self.0.world_mut();
        let mut caps = world.query::<(Entity, &Cap, &Text)>();
        let all: Vec<_> = caps.iter(world).map(|(cap, _, text)| (cap, text.0.clone())).collect();
        let seen = all
            .into_iter()
            .filter(|(cap, text)| self.sees(*cap) && !text.is_empty());
        seen.map(|(_, text)| text).collect()
    }
}

#[test]
fn whoever_plays_with_keys_again_sees_what_he_saw_before() {
    let mut test = Test::of(HeroId::Ambra);
    test.game(|game| game.sap = 2);
    test.asks("rami", 0, 0);
    // Only the first hint stays, and the note about the quest has gone.
    test.knows(&["impara-meta", "impara-visuale", "impara-scheda", "impara-mappa"]);
    test.play(6.0);
    let before = test.all();
    assert!(test.pressed().is_empty(), "nobody has fingers");
    assert!(!test.keys().is_empty());
    test.set(Means::Touch);
    test.set(Fingers {
        stick: Some([Vec2::splat(200.0), Vec2::splat(220.0)]),
        pads: vec![Control::Azione, Control::Schiva],
    });
    test.play(1.0);
    assert_eq!(test.keys(), Vec::<String>::new(), "no key is shown to fingers");
    assert_eq!(test.pressed().len(), 9);
    let touched = test.all();
    test.set(Means::Keys);
    test.play(1.0);
    let after = test.all();
    assert_eq!(before.len(), after.len());
    for (before, after) in before.iter().zip(&after) {
        assert_eq!(before, after);
    }
    assert!(test.pressed().is_empty(), "a click there would strike");
    // The same the other way round
    test.set(Means::Touch);
    test.play(1.0);
    assert_eq!(touched, test.all());
}

/// `ts_ui` sets another scale at the end of a pause, in the same frame and after the display has looked at it.
#[test]
fn another_scale_counts_in_the_very_next_picture() {
    fn grow(mut scale: ResMut<UiScale>) {
        scale.0 = 1.4;
    }
    let mut test = Test::touched();
    let button = test.pad(Control::Azione);
    let width = |test: &Test| test.0.world().get::<Node>(button).expect("it is one").width;
    assert_eq!(width(&test), px(84.0));
    test.0.add_systems(Update, grow.after(ShowSet::Interface));
    test.0.update();
    assert_eq!(width(&test), px(84.0 * (1.0 / 1.4)));
}

#[test]
fn the_big_button_shows_and_says_what_it_does() {
    let mut test = Test::touched();
    let ladder = course()
        .1
        .0
        .iter()
        .position(|vine| vine.is_ladder)
        .expect("there is one");
    let line = test.pads().line();
    let button = test.pad(Control::Azione);
    let size = |test: &Test| test.0.world().get::<UiTransform>(button).expect("it grows").scale.x;
    let weapon = Symbol::Weapon(HeroId::Ambra.weapons()[0]);
    for (action, picture, words) in [
        (MainAction::Grab(0), Symbol::Vine, "Afferra la liana"),
        (MainAction::Grab(ladder), Symbol::Ladder, "Scendi"),
        (MainAction::LetGo, Symbol::LetGo, "Lasciati andare"),
        (MainAction::TakeSeed(1), Symbol::Seed, "Raccogli il\nSeme Antico"),
        (MainAction::Rekindle, Symbol::Heart, "Riaccendi il Cuore\ndella Foresta"),
        (MainAction::Talk(PersonId::Mirta), Symbol::Talk, "Parla con Mirta"),
    ] {
        // For a blow the weapon says it all: a word that never goes would be read as the name of the power beside it.
        test.stand(course().1.0[ladder].anchor, 0.1);
        test.set(MainAction::Attack);
        test.play(0.5);
        assert_eq!(test.picture(Control::Azione), Some(weapon.area()));
        assert!(!test.sees(line) && size(&test) == 1.0);

        test.set(action);
        assert_eq!(test.picture(Control::Azione), Some(picture.area()), "{action:?}");
        assert!(test.sees(line) && test.shows(words), "{words}");
        assert!(size(&test) > 1.0, "{action:?} is news");
        assert_eq!(test.keys(), Vec::<String>::new());
    }
}

#[test]
fn one_button_draws_the_weapon_that_is_not_in_hand() {
    let mut test = Test::touched();
    test.play(2.0);
    let [first, second]: [WeaponId; 2] = HeroId::Ambra.weapons();
    test.pad(Control::ArmaDue);
    assert_eq!(test.picture(Control::ArmaDue), Some(Symbol::Weapon(second).area()));
    let at_rest = test.all();
    test.set(Fingers {
        pads: vec![Control::ArmaDue],
        ..default()
    });
    assert_ne!(at_rest, test.all(), "it shines at once");
    // The weapon has changed, and the finger is still there.
    test.hero(|hero: &mut Hero| hero.held = 1, 0.5);
    let button = test.pad(Control::ArmaUno);
    assert_eq!(test.picture(Control::ArmaDue), Some(Symbol::Weapon(first).area()));
    let size = |test: &Test| test.0.world().get::<UiTransform>(button).expect("it grows").scale.x;
    assert!(size(&test) > 1.0, "it still shines");
    test.set(Fingers::default());
    test.play(0.5);
    assert_eq!(size(&test), 1.0);
    test.hero(|hero: &mut Hero| hero.held = 0, 0.5);
    assert_eq!(at_rest, test.all());
}

#[test]
fn a_power_shows_how_long_it_recharges_and_whether_there_is_energy() {
    let mut test = Test::touched();
    let [first, _]: [PowerId; 2] = HeroId::Ambra.powers();
    assert_eq!(test.picture(Control::PotereUno), Some(Symbol::Power(first).area()));
    let ring = test.pads().ring(0);
    let ink = |test: &Test| {
        let picture = test.pads().picture(Control::PotereUno);
        test.0.world().get::<ImageNode>(picture).expect("it is a picture").color
    };
    assert!(!test.sees(ring));
    let golden = ink(&test);
    let whole = [12.0; 2];
    test.set_recharge([7.4, 0.0], whole);
    assert!(test.sees(ring) && test.shows("8"));
    test.set_recharge([0.0; 2], whole);
    test.play(0.5);
    assert!(!test.sees(ring) && !test.shows("8"));
    assert_eq!(ink(&test), golden);
    test.hero(|energy: &mut Energy| energy.now = 0.0, 0.1);
    assert_ne!(ink(&test), golden, "nobody can use it now");
}

impl Test {
    fn set_recharge(&mut self, left: [f32; 2], whole: [f32; 2]) {
        self.hero(
            |recharge: &mut Recharge| (recharge.left, recharge.whole) = (left, whole),
            0.1,
        );
    }
}

#[test]
fn the_flask_is_a_button_as_long_as_there_is_one() {
    let mut test = Test::touched();
    test.game(|game| game.sap = 2);
    test.pad(Control::Cura);
    assert!(test.shows("2"));
    test.game(|game| game.sap = 0);
    let left: Vec<_> = test.pressed().into_iter().map(|(control, _)| control).collect();
    assert!(!left.contains(&Control::Cura) && left.len() == 8, "{left:?}");
    assert!(!test.shows("0") && !test.shows("2"));
}

#[test]
fn the_stick_lies_under_the_thumb_and_goes_with_it() {
    let mut test = Test::touched();
    test.0.insert_resource(UiScale(0.8));
    let nodes = test.pads().stick();
    assert!(nodes.iter().all(|node| !test.sees(*node)));
    let middle = Vec2::new(160.0, 240.0);
    for (thumb, seen) in [
        (Vec2::new(180.0, 200.0), Vec2::new(180.0, 200.0)),
        // It does not leave its ring.
        (Vec2::new(360.0, 240.0), Vec2::new(212.0, 240.0)),
    ] {
        test.set(Fingers {
            stick: Some([middle, thumb]),
            pads: Vec::new(),
        });
        let places = nodes.map(|node| {
            assert!(test.sees(node));
            let shift = test.0.world().get::<UiTransform>(node).expect("it moves").translation;
            let (Val::Px(x), Val::Px(y)) = (shift.x, shift.y) else {
                panic!("{shift:?}");
            };
            Vec2::new(x, y) * 0.8
        });
        assert!(places[0].distance(middle) < 0.01, "{places:?}");
        assert!(places[1].distance(seen) < 0.01, "{places:?}");
    }
    test.set(Fingers::default());
    assert!(nodes.iter().all(|node| !test.sees(*node)));
}

#[test]
fn hints_speak_of_fingers_and_what_is_learnt_counts_for_both() {
    let mut test = Test::touched();
    test.play(1.5);
    test.teaches("", "Trascina il pollice sinistro per correre");
    // In the middle of it the player touches a key, and then the glass again.
    test.set(Means::Keys);
    test.teaches("Clic", "sul terreno per correre fin lì");
    test.set(Means::Touch);
    test.teaches("", "Trascina il pollice sinistro per correre");
    for _ in 0..240 {
        test.hero(|body: &mut Body| body.mover.feet.x += 0.05, 0.0);
        test.play(1.0 / 60.0);
    }
    let learnt = test.0.world().resource::<Options>().0.learnt.clone();
    assert_eq!(learnt, ["impara-corri"], "it does not come back with keys either");
}

#[test]
fn every_hint_has_words_for_fingers_without_any_key() {
    let hero = Hero {
        id: HeroId::Ambra,
        held: 0,
    };
    for words in hints::told(&hero, Means::Touch) {
        let words = words.to_lowercase();
        for key in ["clic", "invio", "tasto", "tab", "maiusc", "alt ", "premi"] {
            assert!(!words.contains(key), "{words}");
        }
        assert!(
            words.starts_with("tocca")
                || words.contains("pollice")
                || words.starts_with("trascina")
                || words.starts_with("segui")
                || words.starts_with("la luce"),
            "{words}"
        );
    }
}

/// The engine measures the words first and then rounds their box to whole pixels. Words that fit it to a part of a pixel are broken once more
/// after that, and the last one hangs below: "Tocca in volo per afferrare un'altra liana" did so on a phone.
#[test]
fn the_box_of_a_hint_is_as_high_as_its_words() {
    let screens = SCREENS.map(|screen| (screen, Means::Touch));
    let desks = [
        (1280, 720, 1.0),
        (1366, 768, 1.0),
        (1920, 1080, 1.0),
        (2560, 1440, 1.25),
    ];
    let heroes: Vec<_> = HeroId::ALL
        .iter()
        .flat_map(|id| [0, 1].map(|held| Hero { id: *id, held }))
        .collect();
    for (screen, means) in screens.into_iter().chain(desks.map(|desk| (desk, Means::Keys))) {
        let mut glass = Glass::new(screen);
        if means == Means::Keys {
            let scale = (glass.size / Vec2::new(1280.0, 720.0)).min_element();
            glass.test.set(UiScale(scale));
            glass.test.set(means);
        }
        glass.test.play(0.2);
        let (_, _, node) = glass.test.0.world().resource::<hints::Plate>().parts();
        for words in heroes.iter().flat_map(|hero| hints::told(hero, means)) {
            let mut text = glass.test.0.world_mut().get_mut::<Text>(node).expect("it has words");
            text.0.clone_from(&words);
            glass.test.0.update();
            let world = glass.test.0.world();
            let has = world.get::<ComputedNode>(node).expect("it has a box").size.y;
            let needs = world.get::<TextLayoutInfo>(node).expect("it is laid out").size.y;
            assert!(
                has > 1.0 && needs < has + 2.0,
                "\"{words}\" has {has} of {needs} pixels on {screen:?}"
            );
        }
    }
}

#[test]
fn the_task_names_what_a_finger_touches() {
    let mut test = Test::touched();
    let power = text(names::power(HeroId::Ambra.powers()[0]));
    test.asks(LESSON, 3, 0);
    let task = test.task().expect("there is a task");
    assert!(task.contains(&*power), "{task} does not name {power}");
    test.set(Means::Keys);
    let task = test.task().expect("there is a task");
    assert!(task.contains("Tab"), "{task}");
}

/// The engine works for whatever is written, so nothing is while nothing happens.
#[test]
fn at_rest_nothing_is_written() {
    #[derive(Resource, Default)]
    struct Written(usize);
    type Anything = Or<(
        Changed<Node>,
        Changed<Text>,
        Changed<TextFont>,
        Changed<TextColor>,
        Changed<ImageNode>,
        Changed<UiTransform>,
        Changed<Visibility>,
        Or<(
            Changed<BackgroundColor>,
            Changed<BorderColor>,
            Changed<BorderGradient>,
            Changed<BackgroundGradient>,
        )>,
    )>;
    fn count(mut written: ResMut<Written>, nodes: Query<(), Anything>) {
        written.0 = nodes.iter().count();
    }
    for (means, lord) in [Means::Keys, Means::Touch]
        .into_iter()
        .flat_map(|means| [None, Some(EnemyKind::Mapinguari)].map(|lord| (means, lord)))
    {
        let mut test = Test::of(HeroId::Ambra);
        test.0.init_resource::<Written>().add_systems(Last, count);
        test.game(|game| game.sap = 2);
        test.set(means);
        if let Some(lord) = lord {
            test.rise(lord, 9.0);
        }
        test.play(4.0);
        let written = test.0.world().resource::<Written>().0;
        assert_eq!(written, 0, "{means:?}, {lord:?}");
    }
}

#[test]
fn the_new_symbols_are_in_the_picture() {
    let atlas = symbols::atlas();
    let size = atlas.size().as_vec2();
    for symbol in [Symbol::Dodge, Symbol::Swipe, Symbol::Pause] {
        let area = symbol.area();
        assert!(
            area.max.cmple(size).all() && area.min.cmpge(Vec2::ZERO).all(),
            "{symbol:?}"
        );
    }
}
