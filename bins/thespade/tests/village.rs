//! The village in the real forest, with the rules alone, without pictures: whoever begins finds everybody, learns the first lesson around the
//! village, and can do here what the guardians ask for.

use std::thread;

use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_contracts::{
    Answer, AppState, Body, ContractsPlugin, Defeat, Game, Hero, Intent, Journey, MainAction, Person, Phase, Places,
    Realm, Talk, Travel, Vine, Way,
};
use ts_core::{Difficulty, EnemyKind, Errand, Family, HeroId, PersonId, Progress};

const SECOND: u32 = 60;
/// The first lesson ends by itself as soon as the hero is so many metres away from the start (`leaves` in assets/data/story.ron).
const VILLAGE: f32 = 45.0;

fn flat(way: Vec3) -> Vec3 {
    way.with_y(0.0)
}

struct Play {
    app: App,
    /// All of them at rest
    vines: Vec<Vine>,
    places: Places,
}

impl Play {
    fn new(hero: HeroId) -> Self {
        let (realm, vines) = ts_world::realm_of_the_game();
        let (rest, places) = (vines.0.clone(), realm.places.clone());
        let mut app = App::new();
        app.add_plugins((TimePlugin, StatesPlugin, AssetPlugin::default(), ContractsPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .add_plugins((ts_player::PlayerPlugin, ts_powers::PowersPlugin, ts_story::StoryPlugin))
            .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
            .insert_resource(realm)
            .insert_resource(vines)
            .insert_resource(Game(Progress::new(hero, Difficulty::Facile, 1)));
        app.finish();
        app.cleanup();
        // So long the player is in the menus.
        (0..10 * SECOND).for_each(|_| app.update());
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        let mut play = Self {
            app,
            vines: rest,
            places,
        };
        play.wait(SECOND);
        play
    }

    fn step(&mut self, intent: Intent) {
        self.app.insert_resource(intent);
        self.app.update();
        self.app.insert_resource(Intent::default());
    }

    fn wait(&mut self, steps: u32) {
        (0..steps).for_each(|_| self.step(Intent::default()));
    }

    /// Lets the time pass until this is so. Everything that takes longer is a fault, and the hero stands at a place that says why.
    #[track_caller]
    fn until(&mut self, what: &str, seconds: u32, is_so: impl Fn(&mut Self) -> bool) {
        for _ in 0..seconds * SECOND {
            if is_so(self) {
                return;
            }
            self.wait(1);
        }
        let (feet, way, action) = (self.feet(), self.hero::<Way>(), self.action());
        panic!("{what}: not after {seconds} s. At {feet:.1}, {way:?}, Enter means {action:?}");
    }

    fn hero<T: Component + Clone>(&mut self) -> T {
        let world = self.app.world_mut();
        let mut heroes = world.query_filtered::<&T, With<Hero>>();
        heroes.single(world).expect("there is one hero").clone()
    }

    fn feet(&mut self) -> Vec3 {
        self.hero::<Body>().mover.feet
    }

    /// Whether something solid reaches into his body.
    fn is_inside_of_something(&mut self) -> bool {
        let Body { mover, .. } = self.hero::<Body>();
        let (feet, shape) = (mover.feet, mover.shape);
        let solids = &self.app.world().resource::<Realm>().solids;
        let mut near = solids.capsules_in(feet - Vec3::ONE, feet + Vec3::new(1.0, shape.height, 1.0));
        near.any(|solid| {
            let (a, way) = (solid.segment.a, solid.segment.b - solid.segment.a);
            (0..=20).any(|part| {
                let body = feet + Vec3::Y * (shape.radius + (shape.height - 2.0 * shape.radius) * part as f32 / 20.0);
                let along = ((body - a).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
                (a + way * along).distance(body) < solid.radius + shape.radius - 0.05
            })
        })
    }

    fn stands(&mut self) -> bool {
        self.hero::<Body>().mover.ground.is_some()
    }

    /// Metres from the place where the game begins, over the ground.
    fn away(&self, place: Vec3) -> f32 {
        flat(place - self.places.start).length()
    }

    fn ground(&self, place: Vec3) -> f32 {
        self.app.world().resource::<Realm>().solids.ground(place.x, place.z)
    }

    fn action(&self) -> MainAction {
        *self.app.world().resource()
    }

    fn phase(&self) -> Phase {
        *self.app.world().resource::<State<Phase>>().get()
    }

    fn game(&self) -> &Progress {
        &self.app.world().resource::<Game>().0
    }

    /// The open task of a quest.
    fn task(&self, quest: &str) -> Option<u8> {
        let errands = &self.game().errands;
        errands
            .iter()
            .find(|errand| errand.name == quest)
            .map(|errand| errand.step)
    }

    fn people(&mut self) -> Vec<(PersonId, Vec3)> {
        let world = self.app.world_mut();
        let mut people = world.query::<(&Person, &Transform)>();
        people
            .iter(world)
            .map(|(person, place)| (person.id, place.translation))
            .collect()
    }

    fn person(&mut self, id: PersonId) -> Vec3 {
        let people = self.people();
        let person = people.iter().find(|(person, _)| *person == id);
        person.unwrap_or_else(|| panic!("{id:?} is not in the village")).1
    }

    /// A click from right above, where no trunk is between.
    fn click(&mut self, at: Vec3) {
        self.step(Intent {
            pointer: Some(Ray3d::new(at + Vec3::Y * 2.5, Dir3::NEG_Y)),
            click: true,
            ..default()
        });
    }

    /// Goes to somebody with one click, talks with Enter, reads to the end, and says this where there is something to choose. Returns the pages.
    fn talk_to(&mut self, who: PersonId, choice: u8) -> Vec<&'static str> {
        let place = self.person(who);
        self.click(place);
        self.until(&format!("the way to {who:?}"), 12, |play| {
            play.action() == MainAction::Talk(who) && play.stands()
        });
        self.step(Intent {
            main: true,
            ..default()
        });
        self.wait(1);
        assert_eq!(self.phase(), Phase::Talking, "{who:?} says nothing");
        let mut pages = Vec::new();
        while let Some(page) = self.app.world().resource::<Talk>().0.clone() {
            assert_eq!(page.who, who);
            assert!(pages.len() < 20, "it never ends: {pages:?}");
            pages.push(page.text);
            let answer = Answer(if page.answers.len() > 1 { choice } else { 0 });
            self.app.world_mut().write_message(answer);
            self.wait(2);
        }
        assert_eq!(self.phase(), Phase::Running);
        pages
    }

    /// One word from the map: he goes there by himself.
    fn travel(&mut self, what: &str, to: Vec3) {
        self.app.world_mut().write_message(Travel(to));
        self.wait(1);
        self.until(what, 240, |play| play.app.world().resource::<Journey>().to.is_none());
        self.until(what, 5, Self::stands);
    }

    fn defeat(&mut self, family: Family) {
        let enemy = EnemyKind::ALL.iter().copied().find(|kind| kind.family() == family);
        self.app.world_mut().write_message(Defeat {
            who: Entity::PLACEHOLDER,
            enemy,
            at: Vec3::ZERO,
        });
        self.wait(2);
    }
}

/// Each hero has the others around him.
#[test]
fn everybody_in_the_village_can_be_reached_and_talks() {
    thread::scope(|scope| {
        for hero in HeroId::ALL {
            scope.spawn(move || {
                let mut play = Play::new(*hero);
                let people = play.people();
                assert_eq!(people.len(), 4, "{hero:?}: {people:?}");
                for (who, place) in people {
                    let (ground, away) = (play.ground(place), play.away(place));
                    assert!(
                        (place.y - ground).abs() < 0.01,
                        "{who:?} at {place:.1}, the ground is at {ground:.1}"
                    );
                    // `away` and `search` in the data put nobody farther away.
                    assert!(away < 14.0, "{who:?} is {away:.1} m from the start");
                    let pages = play.talk_to(who, 0);
                    let name = format!("dialogo-{who:?}-").to_lowercase();
                    let strange = pages.iter().find(|page| !page.starts_with(&name));
                    assert!(strange.is_none() && !pages.is_empty(), "{who:?} says {pages:?}");
                }
                assert_eq!(
                    play.game().errands.len(),
                    4,
                    "the lesson and three quests: {:?}",
                    play.game().errands
                );
            });
        }
    });
}

/// What Mirta asks for can be done around the village: farther away her lesson would end while somebody does as he is told.
#[test]
fn the_first_lesson_is_learnt_around_the_village() {
    thread::scope(|scope| {
        for hero in HeroId::ALL {
            scope.spawn(move || {
                let mut play = Play::new(*hero);
                assert_eq!(play.task("passi"), Some(0));
                play.talk_to(PersonId::Mirta, 0);
                assert_eq!(play.task("passi"), Some(1), "{hero:?}: up a ladder");

                // The compass shows the nearest one.
                let near = |play: &Play, wanted: bool, from: Vec3| {
                    let all = play.vines.iter().filter(|vine| vine.is_ladder == wanted).copied();
                    all.min_by(|a, b| a.tip.distance(from).total_cmp(&b.tip.distance(from)))
                        .expect("a vine")
                };
                let feet = play.feet();
                let ladder = near(&play, true, feet);
                assert!(
                    play.away(ladder.tip) < VILLAGE - 10.0,
                    "the ladder is {:.0} m away",
                    play.away(ladder.tip)
                );
                play.click(ladder.tip + Vec3::Y * 1.5);
                play.until("up the ladder", 30, |play| {
                    play.task("passi") == Some(2) && play.stands()
                });

                let feet = play.feet();
                let vine = near(&play, false, feet);
                play.click(vine.tip + Vec3::Y);
                play.until("onto the vine", 30, |play| matches!(play.hero::<Way>(), Way::Vine(_)));
                play.until("off the vine", 30, |play| {
                    play.step(Intent {
                        main: play.action() == MainAction::LetGo,
                        ..default()
                    });
                    play.stands()
                });
                assert_eq!(
                    play.task("passi"),
                    Some(3),
                    "{hero:?}: the first superpower, after {:.1}",
                    play.feet()
                );

                for (slot, next) in [(0, 4), (1, 5)] {
                    let mut powers = [false; 2];
                    powers[slot] = true;
                    play.step(Intent { powers, ..default() });
                    play.until(&format!("superpower {slot}"), 20, |play| {
                        play.task("passi") == Some(next)
                    });
                    play.wait(2 * SECOND);
                }
                let mirta = play.person(PersonId::Mirta);
                assert_eq!(play.game().sap, 0);
                play.travel("back to Mirta", mirta);
                let pages = play.talk_to(PersonId::Mirta, 0);
                assert!(pages.contains(&"dialogo-mirta-linfa"), "{hero:?}: {pages:?}");
                assert_eq!(play.task("passi"), Some(Errand::DONE));
                assert!(play.game().sap >= 3, "{hero:?}: {} flasks", play.game().sap);
            });
        }
    });
}

/// Whoever is played asks nobody for anything, so each quest is done by another hero.
#[test]
fn what_the_guardians_ask_for_can_be_done_in_this_forest() {
    let quests: [(&str, PersonId, HeroId, fn(&mut Play)); 4] = [
        ("rami", PersonId::Ambra, HeroId::Toro, |play| {
            (0..3).for_each(|_| play.defeat(Family::Mostro));
            // Three vines without the ground in between: the way to a seed has more of them.
            let seed = play.places.seeds[0];
            play.travel("over the vines", seed);
        }),
        ("campana", PersonId::Toro, HeroId::Iara, |play| {
            (0..2).for_each(|_| play.defeat(Family::Troll));
        }),
        ("acque", PersonId::Iara, HeroId::Zeno, |play| {
            let start = play.places.start;
            let mut altars = play.places.altars.clone();
            altars.sort_by(|a, b| a.distance(start).total_cmp(&b.distance(start)));
            for altar in &altars[..3] {
                play.travel("to an altar", *altar);
                play.wait(SECOND);
            }
        }),
        ("ferri", PersonId::Zeno, HeroId::Ambra, |play| {
            (0..3).for_each(|_| play.defeat(Family::Robot));
            let place = play.places.landmarks.iter().find(|mark| mark.name == "luogo-cantiere");
            let place = place.expect("the place of the robots").center;
            play.travel("to the place of the robots", place);
        }),
    ];
    thread::scope(|scope| {
        for (quest, giver, hero, deeds) in quests {
            scope.spawn(move || {
                let mut play = Play::new(hero);
                play.talk_to(PersonId::Mirta, 1);
                assert_eq!(
                    play.task("passi"),
                    Some(Errand::DONE),
                    "{hero:?} knows all that already"
                );
                assert_eq!(play.task(quest), None);
                play.talk_to(giver, 0);
                assert_eq!(play.task(quest), Some(0), "{quest}");
                let before = (play.game().level, play.game().experience);
                deeds(&mut play);
                let (open, feet) = (play.task(quest), play.feet());
                let home = play.person(giver);
                play.travel("back to the village", home);
                play.talk_to(giver, 0);
                assert_eq!(
                    play.task(quest),
                    Some(Errand::DONE),
                    "{quest}: task {open:?} was open at {feet:.0}, {:?}",
                    play.game().errands
                );
                assert!(
                    (play.game().level, play.game().experience) > before,
                    "{quest} is worth nothing"
                );
            });
        }
    });
}

/// A leap or a roll may end on top of a stone or of a fallen trunk.
#[test]
fn whoever_stands_on_a_stone_gets_down_with_one_click() {
    let mut play = Play::new(HeroId::Ambra);
    let low: Vec<Vec3> = {
        let solids = &play.app.world().resource::<Realm>().solids;
        let tops = solids.capsules().iter().map(|capsule| {
            let (a, b) = (capsule.segment.a, capsule.segment.b);
            a.midpoint(b).with_y(a.y.max(b.y) + capsule.radius)
        });
        tops.filter(|top| (0.4..2.5).contains(&(top.y - solids.ground(top.x, top.z))))
            .collect()
    };
    let (mut tried, mut stuck) = (0, Vec::new());
    for top in low.iter().step_by((low.len() / 60).max(1)) {
        let world = play.app.world_mut();
        let mut heroes = world.query_filtered::<&mut Body, With<Hero>>();
        for mut body in heroes.iter_mut(world) {
            body.mover.feet = *top + Vec3::Y * 0.1;
        }
        play.wait(SECOND);
        let from = play.feet();
        let height = from.y - play.ground(from);
        // Whoever has slid down does not need any help, and into a tree or between the bars of something nobody gets but by this test.
        if !play.stands() || height < 0.3 || play.is_inside_of_something() {
            continue;
        }
        tried += 1;
        // Towards the middle of the world: its rim is too steep for everybody.
        let ahead = from - flat(from).normalize() * 6.0;
        play.click(ahead.with_y(play.ground(ahead)));
        play.wait(3 * SECOND);
        if flat(play.feet() - from).length() < 1.0 {
            stuck.push(format!("{height:.2} m above the ground at {from:.1}"));
        }
    }
    println!(
        "{} low things, stood on {tried} of them, stuck on {}",
        low.len(),
        stuck.len()
    );
    assert!(
        tried > 10 && stuck.is_empty(),
        "{tried} tried, stuck on {}: {stuck:#?}",
        stuck.len()
    );
}
