//! The life of the village without a window: who is there, what is said, what counts for a quest and what it brings.

use ts_collision::{Capsule, Solids};
use ts_contracts::{Act, Body, Deed, Defeat, Effect, Hero, Places, Respawn, Vine, Way};
use ts_core::{Difficulty, EnemyKind, Errand, HeroId, Progress};
use ts_quests::{Event, Quest};

use super::*;
use crate::deeds::Deeds;
use crate::glow::{Flame, Lamp};
use crate::tests::Test;

fn finished(name: &str) -> Errand {
    Errand {
        name: name.into(),
        step: Errand::DONE,
        count: 0,
    }
}

impl Test {
    fn people(&mut self) -> Vec<(Person, Transform)> {
        let world = self.0.world_mut();
        let mut people = world.query::<(&Person, &Transform)>();
        people.iter(world).map(|(person, place)| (*person, *place)).collect()
    }

    fn person(&mut self, id: PersonId) -> (Person, Transform) {
        let people = self.people();
        *people
            .iter()
            .find(|(person, _)| person.id == id)
            .expect("somebody is missing")
    }

    fn page(&self) -> Option<Speech> {
        self.0.world().resource::<Talk>().0.clone()
    }

    /// Goes to somebody and presses Enter.
    fn talk_to(&mut self, who: PersonId) {
        let place = self.person(who).1.translation;
        self.stand(place + Vec3::X * 1.5);
        self.press(MainAction::Talk(who));
        assert_eq!(self.phase(), Phase::Talking, "{who:?} says nothing");
    }

    fn answer(&mut self, answer: Answer) {
        self.0.world_mut().write_message(answer);
        self.play(0.05);
    }

    /// Reads to the end and gives this answer where there is something to choose. Returns what was said.
    fn read(&mut self, choice: u8) -> Vec<&'static str> {
        let mut pages = Vec::new();
        while let Some(page) = self.page() {
            assert_eq!(self.phase(), Phase::Talking);
            assert!(pages.len() < 20, "it never ends: {pages:?}");
            pages.push(page.text);
            self.answer(Answer(if page.answers.len() > 1 { choice } else { 0 }));
        }
        assert_eq!(self.phase(), Phase::Running);
        pages
    }

    /// Task and count of a quest.
    fn errand(&self, name: &str) -> Option<(u8, u32)> {
        self.game().errand(name).map(|errand| (errand.step, errand.count))
    }

    /// How often this was heard.
    fn count(&self, sound: Sound) -> usize {
        self.heard().sounds.iter().filter(|heard| **heard == sound).count()
    }

    fn defeat(&mut self, kind: EnemyKind) {
        self.0.world_mut().write_message(Defeat {
            who: Entity::PLACEHOLDER,
            enemy: Some(kind),
            at: Vec3::ZERO,
        });
        self.play(0.05);
    }

    /// Writes into the hero what the crates of others write there.
    fn set(&mut self, part: impl Component) {
        let world = self.0.world_mut();
        let hero = world.query_filtered::<Entity, With<Hero>>().single(world).unwrap();
        world.entity_mut(hero).insert(part);
    }

    fn cast(&mut self, slot: u8) {
        for deed in [Some(Deed::Cast(slot)), None] {
            self.set(Act {
                deed,
                seconds: 0.0,
                lasts: 1.0,
            });
            self.play(0.1);
        }
    }

    /// Hangs on a vine and lets go of it in the air.
    fn swing(&mut self, vine: usize) {
        let mut heroes = self.0.world_mut().query_filtered::<&mut Body, With<Hero>>();
        heroes.single_mut(self.0.world_mut()).unwrap().mover.ground = None;
        for way in [Way::Vine(vine), Way::Free] {
            self.set(way);
            self.play(0.1);
        }
    }

    fn go(&mut self, state: AppState) {
        self.0.world_mut().resource_mut::<NextState<AppState>>().set(state);
        self.play(0.1);
    }

    /// The player saves, closes the game and goes on with it another day.
    fn again(&self) -> Self {
        let mut progress = self.game().clone();
        progress.place = Some([0.0; 3]);
        progress.seconds_played = 600.0;
        let saved = ron::to_string(&progress).unwrap();
        Self::new(ron::from_str(&saved).unwrap())
    }
}

/// A game in which this hero has learnt enough and nobody has asked anything yet.
fn learnt(hero: HeroId) -> Progress {
    let mut progress = Progress::new(hero, Difficulty::Facile, 1);
    ts_quests::begin(&mut progress);
    ts_quests::happen(&mut progress, Event::Left);
    progress
}

fn quest(name: &str) -> &'static Quest {
    ts_quests::quests().iter().find(|quest| quest.name == name).unwrap()
}

#[test]
fn whoever_was_not_chosen_stands_in_the_village() {
    for hero in HeroId::ALL {
        let mut test = Test::new(Progress::new(*hero, Difficulty::Facile, 1));
        let start = test.places().start;
        let mut here: Vec<_> = test.people().iter().map(|(person, _)| person.id).collect();
        here.sort();
        let others = PersonId::ALL.iter().copied().filter(|id| id.hero() != Some(*hero));
        assert_eq!(here, others.collect::<Vec<_>>(), "with {hero:?}");
        for (person, place) in test.people() {
            assert_eq!(person.does, Does::Stands);
            let at = place.translation;
            let ground = test.0.world().resource::<Realm>().solids.ground(at.x, at.z);
            assert_eq!(at.y, ground, "{person:?} does not stand on the ground");
            assert!(at.distance(start) < 12.0, "{person:?} is far from the village: {at}");
            let to_start = (start - at).with_y(0.0).normalize();
            assert!(
                place.forward().dot(to_start) > 0.999,
                "{person:?} turns his back to the hero"
            );
            assert!(place.up().y > 0.999);
        }
        test.go(AppState::MainMenu);
        assert_eq!(test.people().len(), 0, "they belong to the game");
        test.go(AppState::InGame);
        assert_eq!(test.people().len(), 4, "nobody is there twice");
    }
}

/// Where people.ron wants somebody.
fn usual(who: PersonId, places: &Places) -> Vec3 {
    let person = ts_quests::people().iter().find(|person| person.id == who).unwrap();
    let way = Quat::from_rotation_y(places.start_yaw - person.turn.to_radians()) * Vec3::NEG_Z;
    places.start + way * person.away
}

#[test]
fn in_a_free_place_they_stand_where_the_data_say() {
    let open = |realm: &mut Realm, vines: &mut Vines| {
        let height = realm.solids.ground(-300.0, -300.0);
        realm.solids = Solids::new(200.0, 3, |_, _| height, Vec::new(), Vec::new());
        realm.places.start_yaw = 2.0;
        realm.places.altars.clear();
        vines.0.clear();
    };
    let mut test = Test::at(Progress::new(HeroId::Toro, Difficulty::Facile, 1), open);
    let places = test.places();
    for (person, place) in test.people() {
        let apart = (place.translation - usual(person.id, &places)).with_y(0.0).length();
        assert!(apart < 1e-3, "{person:?} stands {apart} m from his place");
    }
    // Mirta waits a little to the left of the way that the hero looks at the beginning, where the player sees her at once.
    let to_mirta = test.person(PersonId::Mirta).1.translation - places.start;
    let look = Quat::from_rotation_y(places.start_yaw) * Vec3::NEG_Z;
    let right = Quat::from_rotation_y(places.start_yaw) * Vec3::X;
    assert!(to_mirta.dot(look) > 3.0 && (-2.5..-1.0).contains(&to_mirta.dot(right)));
}

/// Trunks on the usual places of two of them, a seed at a third, and a vine that can be reached from the ground beside Mirta.
fn crowded(realm: &mut Realm, vines: &mut Vines) {
    let at = |who| usual(who, &realm.places);
    let mut capsules = realm.solids.capsules().to_vec();
    for who in [PersonId::Zeno, PersonId::Mirta] {
        let foot = at(who);
        // One right there, and one beside it that leaves a gap between them.
        for shift in [Vec3::ZERO, Vec3::new(2.2, 0.0, 0.6)] {
            capsules.push(Capsule::new(
                foot + shift - Vec3::Y * 2.0,
                foot + shift + Vec3::Y * 30.0,
                0.5,
            ));
        }
    }
    let beside = at(PersonId::Mirta) + Vec3::new(-2.0, 13.0, 1.0);
    vines.0.push(Vine::ladder(beside, 11.0));
    realm.places.seeds[1] = at(PersonId::Toro);
    let old = &realm.solids;
    let size = old.terrain().scale().x;
    realm.solids = Solids::new(
        size,
        size as usize + 1,
        |x, z| old.ground(x, z),
        capsules,
        old.floors().to_vec(),
    );
}

/// The way finder knows nothing of the people, so the hero has to get past them on every side. And who stands beside somebody and
/// presses Enter means to talk, not to take a seed or to climb.
#[test]
fn nobody_stands_in_the_way() {
    let tuning = ts_traversal::tuning();
    let (talk, near) = (tuning.near.talk, &tuning.near);
    let as_it_is: fn(&mut Realm, &mut Vines) = |_, _| {};
    for (forest, change) in [("the course", as_it_is), ("a crowded one", crowded)] {
        for hero in HeroId::ALL {
            let mut test = Test::at(Progress::new(*hero, Difficulty::Facile, 1), change);
            let places = test.places();
            let people = test.people();
            assert_eq!(people.len(), 4);
            for (index, (person, place)) in people.iter().enumerate() {
                let at = place.translation;
                let who = format!("{:?} in {forest}, at {at}", person.id);
                let world = test.0.world();
                let solids = &world.resource::<Realm>().solids;
                for trunk in solids.capsules() {
                    let gap = at.xz().distance(trunk.segment.a.xz()) - trunk.radius;
                    assert!(gap > 1.5, "{who}: a trunk is {gap} m away");
                }
                for seed in places.seeds {
                    assert!(at.distance(seed) > talk + near.seed, "{who}: too near to a seed");
                }
                assert!(
                    at.distance(places.heart) > talk + near.heart,
                    "{who}: too near to the heart"
                );
                for ladder in world.resource::<Vines>().0.iter().filter(|vine| vine.is_ladder) {
                    let apart = at.xz().distance(ladder.tip.xz());
                    assert!(apart > talk + tuning.climb.reach, "{who}: a ladder is {apart} m away");
                }
                for altar in &places.altars {
                    assert!(at.distance(*altar) > 2.0, "{who}: in the light of an altar");
                }
                assert!(at.distance(places.start) > 2.5, "{who}: too near to the start");
                for (other, elsewhere) in &people[..index] {
                    let apart = at.distance(elsewhere.translation);
                    assert!(apart > 2.0, "{who}: {:?} is {apart} m away", other.id);
                }
            }
        }
    }
}

#[test]
fn a_conversation_goes_page_by_page_and_the_world_waits() {
    let mut test = Test::begin();
    *test.0.world_mut().resource_mut::<MainAction>() = MainAction::Talk(PersonId::Mirta);
    test.play(0.5);
    assert_eq!(
        (test.phase(), test.page()),
        (Phase::Running, None),
        "nobody has asked for it"
    );

    // The first page and the phase come in the same step: nobody ever sees an empty page.
    test.0.world_mut().resource_mut::<Intent>().main = true;
    test.0.update();
    test.0.world_mut().resource_mut::<Intent>().main = false;
    let first = test.page().expect("she says something");
    assert_eq!((first.who, first.text), (PersonId::Mirta, "dialogo-mirta-inizio-1"));
    assert_eq!(first.answers, ["risposta-avanti"]);
    test.0.update();
    assert_eq!(test.phase(), Phase::Talking);
    test.play(0.1);
    assert_eq!(test.person(PersonId::Mirta).0.does, Does::Talks);
    assert_eq!(test.person(PersonId::Toro).0.does, Does::Stands);

    for page in [
        "dialogo-mirta-inizio-2",
        "dialogo-mirta-inizio-3",
        "dialogo-mirta-inizio-4",
    ] {
        test.answer(Answer(0));
        assert_eq!(test.page().unwrap().text, page);
    }
    assert_eq!(test.page().unwrap().answers, ["risposta-salgo", "risposta-so-gia"]);
    // There is no such answer.
    test.answer(Answer(9));
    assert_eq!(
        (test.phase(), test.page().unwrap().text),
        (Phase::Talking, "dialogo-mirta-inizio-4")
    );
    assert_eq!(
        (test.errand("passi"), test.heard().keeps),
        (Some((0, 0)), 0),
        "not before it is over"
    );
    test.answer(Answer(0));
    assert_eq!((test.phase(), test.page()), (Phase::Running, None));
    assert_eq!((test.errand("passi"), test.heard().keeps), (Some((1, 0)), 1));
    test.play(0.1);
    assert_eq!(test.person(PersonId::Mirta).0.does, Does::Stands);
    let voices = test.heard().sounds.iter();
    let voices = voices.filter(|sound| **sound == Sound::Speech(PersonId::Mirta)).count();
    assert_eq!(voices, 4, "one murmur for every page");

    // An answer that comes too late means nobody.
    test.answer(Answer(0));
    test.play(0.2);
    assert_eq!((test.phase(), test.page()), (Phase::Running, None));
    // Mirta has told what the forest needs. It does not have to be said a second time.
    test.play(12.0);
    assert_eq!(test.heard().banners, [""; 0]);
}

/// Esc skips words, and nothing that matters: the lesson of Mirta goes on, and a quest that was not read is not accepted.
#[test]
fn whoever_skips_the_words_loses_nothing() {
    let mut test = Test::begin();
    test.talk_to(PersonId::Mirta);
    test.answer(Answer::SKIP);
    assert_eq!((test.phase(), test.errand("passi")), (Phase::Running, Some((1, 0))));
    test.talk_to(PersonId::Toro);
    test.answer(Answer::SKIP);
    assert_eq!((test.phase(), test.errand("campana")), (Phase::Running, None));
    // He asks again, and takes no for an answer.
    test.talk_to(PersonId::Toro);
    let pages = test.read(1);
    assert_eq!(pages.last(), Some(&"dialogo-toro-rinvio"));
    assert_eq!(test.errand("campana"), None);
    // Mirta was not heard, so the forest itself tells what this is all about.
    test.play(12.0);
    assert_eq!(test.heard().banners, ["storia-inizio", "storia-compito"]);
}

/// The acceptance of the whole item: talk, accept, defeat, return, gift, with a saved game in the middle and at the end.
#[test]
fn a_quest_from_the_first_word_to_the_gift() {
    let mut test = Test::new(learnt(HeroId::Ambra));
    test.talk_to(PersonId::Toro);
    let offer = [
        "dialogo-toro-offerta-1",
        "dialogo-toro-offerta-2",
        "dialogo-toro-offerta-3",
    ];
    assert_eq!(test.read(0), offer);
    assert_eq!(test.errand("campana"), Some((0, 0)));
    assert_eq!(test.game().follows.as_deref(), Some("campana"), "the compass shows it");
    assert_eq!(test.heard().keeps, 1);
    assert!(test.heard().sounds.contains(&Sound::ErrandNew));

    test.defeat(EnemyKind::RagnoTessitore);
    assert_eq!(test.errand("campana"), Some((0, 0)), "this was no Troll");
    test.defeat(EnemyKind::TrollDiFango);
    assert_eq!(test.errand("campana"), Some((0, 1)));

    // The player goes on another day.
    let mut test = test.again();
    assert_eq!(test.errand("campana"), Some((0, 1)));
    test.talk_to(PersonId::Toro);
    assert_eq!(test.read(0), ["dialogo-toro-troll"]);
    test.defeat(EnemyKind::TrollDiPietra);
    assert_eq!(test.errand("campana"), Some((1, 0)), "every Troll counts");
    assert_eq!(test.heard().banners, ["avviso-campana"]);
    assert_eq!(test.heard().keeps, 1);

    let before = test.game().clone();
    test.talk_to(PersonId::Toro);
    let here = test.person(PersonId::Toro).1.translation + Vec3::X * 1.5;
    assert_eq!(test.count(Sound::Bell), 1, "he says how well it sings");
    assert_eq!(test.read(0), ["dialogo-toro-grazie-1", "dialogo-toro-grazie-2"]);
    assert!(test.game().has_finished("campana"));
    assert_eq!(
        test.game().follows,
        None,
        "the compass shows the way to the seeds again"
    );
    let mut expected = before.clone();
    ts_rules::learn(&mut expected, quest("campana").worth);
    let got = |progress: &Progress| (progress.level, progress.experience);
    assert_eq!(got(test.game()), got(&expected));
    assert_eq!(test.game().sap, 3, "a finished quest fills the flasks");
    // The gift of Toro. Whoever has reached a new level has more life anyway.
    expected.errands.clear();
    let gift = ts_rules::life_of(test.game()) / ts_rules::life_of(&expected);
    assert!((gift - 1.15).abs() < 0.01, "{gift} times the life");
    assert!(test.heard().sounds.contains(&Sound::ErrandDone));
    assert_eq!(test.heard().keeps, 2);
    let lights = test.heard().bursts.iter();
    let lights: Vec<_> = lights.filter(|burst| burst.effect == Effect::Seed).collect();
    assert_eq!(lights.len(), 1, "a new level has its own light");
    assert!(lights[0].at.distance(here) < 0.1, "nobody sees it");

    let mut test = test.again();
    assert!(test.game().has_finished("campana"));
    test.talk_to(PersonId::Toro);
    assert_eq!(test.read(0), ["dialogo-toro-dopo"], "he knows it");
}

#[test]
fn the_first_lesson_is_learnt_by_doing() {
    let mut test = Test::begin();
    let start = test.places().start;
    // Whoever does everything before he was asked has to do it again: nothing is said about it before.
    test.cast(0);
    test.swing(0);
    assert_eq!(test.errand("passi"), Some((0, 0)));
    test.talk_to(PersonId::Mirta);
    test.read(0);
    assert_eq!(test.errand("passi"), Some((1, 0)));
    // On a stone he does not stand among the branches yet, and whoever flies past does not stand.
    test.stand(start + Vec3::Y * 3.0);
    assert_eq!(test.errand("passi"), Some((1, 0)));
    test.stand(Vec3::new(1.5, 10.0, 0.0));
    assert_eq!(test.errand("passi"), Some((2, 0)));
    test.swing(0);
    assert_eq!(test.errand("passi"), Some((3, 0)));
    test.cast(1);
    assert_eq!(test.errand("passi"), Some((3, 0)), "first the other one");
    test.cast(0);
    assert_eq!(test.errand("passi"), Some((4, 0)));
    test.cast(1);
    assert_eq!(test.errand("passi"), Some((5, 0)));
    assert_eq!((test.game().sap, test.game().experience), (0, 0));
    assert_eq!(test.heard().keeps, 5, "it is saved after every step");
    test.talk_to(PersonId::Mirta);
    assert_eq!(
        test.read(0),
        ["dialogo-mirta-pronto", "dialogo-mirta-linfa", "dialogo-mirta-parti"]
    );
    assert!(test.game().has_finished("passi"));
    assert_eq!((test.game().sap, test.game().experience), (3, quest("passi").worth));
}

/// What Toro, Ambra and Zeno promise after their quests is there.
#[test]
fn the_bell_greets_whoever_comes_home_after_it_has_been_found() {
    let come_home = |test: &mut Test| {
        let start = test.places().start;
        let before = test.count(Sound::Bell);
        test.stand(start + Vec3::X * 95.0);
        for far in [60.0, 41.0] {
            test.stand(start + Vec3::X * far);
        }
        assert_eq!(test.count(Sound::Bell), before, "he is not there yet");
        test.stand(start + Vec3::X * 39.0);
        test.stand(start + Vec3::X * 80.0);
        test.stand(start);
        test.count(Sound::Bell) - before
    };
    let mut test = Test::begin();
    assert_eq!(come_home(&mut test), 0, "the Trolls have it");
    let mut done = Progress::new(HeroId::Ambra, Difficulty::Facile, 1);
    done.errands = vec![finished("campana")];
    let mut test = Test::new(done);
    assert_eq!(
        test.count(Sound::Bell),
        0,
        "whoever goes on in the village has not come home"
    );
    assert_eq!(
        come_home(&mut test),
        1,
        "once, and not at every step around the village"
    );
    assert_eq!(come_home(&mut test), 1);
    // Where Toro is the hero, nobody has stolen it.
    let mut test = Test::new(Progress::new(HeroId::Toro, Difficulty::Facile, 1));
    assert_eq!(come_home(&mut test), 1);
}

#[test]
fn the_first_toucan_is_heard_when_ambra_hears_it() {
    let mut done = Progress::new(HeroId::Zeno, Difficulty::Facile, 1);
    done.errands = vec![
        finished("passi"),
        Errand {
            name: "rami".into(),
            step: 2,
            count: 0,
        },
    ];
    let mut test = Test::new(done);
    test.talk_to(PersonId::Ambra);
    assert_eq!(test.count(Sound::Toucan), 1);
    let pages = test.read(0);
    assert_eq!(pages[0], "dialogo-ambra-grazie-1");
    assert_eq!(test.count(Sound::Toucan), 1, "only on that page");
}

#[test]
fn the_lamps_of_zeno_hang_on_every_ladder_near_the_camera() {
    let lamps = |errands: Vec<Errand>, far: f32| {
        let mut progress = Progress::new(HeroId::Ambra, Difficulty::Facile, 1);
        progress.errands = errands;
        let mut test = Test::at(progress, |_, vines| {
            for vine in vines.0.iter_mut().filter(|vine| vine.is_ladder) {
                *vine = vine.with_rungs(ts_contracts::Rungs {
                    aside: Vec3::Z,
                    step: 0.42,
                    half: 0.21,
                });
            }
        });
        let world = test.0.world_mut();
        let vines = world.resource::<Vines>().0.iter();
        let ladders: Vec<Vine> = vines.filter(|vine| vine.is_ladder).copied().collect();
        let camera = Transform::from_translation(ladders[0].tip + Vec3::X * far);
        world.spawn((ts_contracts::MainCamera, GlobalTransform::from(camera)));
        test.play(0.1);
        let world = test.0.world_mut();
        let mut lamps = world.query_filtered::<(&Visibility, &Transform), With<Lamp>>();
        let lamps: Vec<_> = lamps
            .iter(world)
            .map(|(lamp, place)| (*lamp, place.translation))
            .collect();
        assert_eq!(lamps.len(), ladders.len());
        for ((_, place), ladder) in lamps.iter().zip(&ladders) {
            let (up, aside) = (place.y - ladder.tip.y, (place - ladder.tip).with_y(0.0));
            assert!((2.4..3.0).contains(&up), "over the heads and before the eyes: {up}");
            assert!((aside.length() - 0.21).abs() < 0.01, "at the end of a rung: {aside}");
        }
        let is_lit = lamps[0].0 != Visibility::Hidden;
        // Its glow is a flat disc that turns towards whoever looks. Here nobody draws, so nobody says that it is seen.
        let mut flames = world.query_filtered::<Entity, With<Flame>>();
        for flame in flames.iter(world).collect::<Vec<_>>() {
            world.entity_mut(flame).insert(InheritedVisibility::VISIBLE);
        }
        test.play(0.1);
        let world = test.0.world_mut();
        let mut flames = world.query_filtered::<(&Transform, &ChildOf), With<Flame>>();
        for (flame, lamp) in flames.iter(world) {
            let lamp = world.entity(lamp.parent()).get::<Transform>().unwrap();
            let way = (camera.translation - lamp.translation).with_y(0.0).normalize();
            assert!(
                (lamp.rotation * flame.rotation).mul_vec3(Vec3::Z).dot(way) > 0.99,
                "{way}"
            );
        }
        is_lit
    };
    assert!(!lamps(vec![], 5.0), "nobody has helped him yet");
    assert!(lamps(vec![finished("ferri")], 5.0));
    assert!(
        !lamps(vec![finished("ferri")], 70.0),
        "from afar they would only cost time"
    );
}

/// One cast counts once, however many steps it lasts, and a second one of the same power counts again.
#[test]
fn a_superpower_counts_when_it_begins() {
    let mut deeds = Deeds::default();
    let act = |slot, seconds| Act {
        deed: Some(Deed::Cast(slot)),
        seconds,
        lasts: 1.0,
    };
    let idle = Act::default();
    let acts = [
        idle,
        act(0, 0.0),
        act(0, 0.5),
        act(0, 0.9),
        act(0, 0.1),
        act(1, 0.2),
        idle,
        act(1, 0.0),
    ];
    let casts: Vec<_> = acts.iter().filter_map(|act| deeds.cast(act)).collect();
    assert_eq!(casts, [0, 0, 1, 1]);
}

/// Nobody is held up by the lesson.
#[test]
fn whoever_goes_his_own_way_has_learnt_enough() {
    let leave = |test: &mut Test| {
        let start = test.places().start;
        test.stand(start + Vec3::X * 44.0);
        assert!(!test.game().has_finished("passi"));
        test.stand(start + Vec3::X * 46.0);
    };
    let take = |test: &mut Test| {
        let seed = test.places().seeds[0];
        test.stand(seed);
        test.press(MainAction::TakeSeed(0));
    };
    let refuse = |test: &mut Test| {
        test.talk_to(PersonId::Mirta);
        let pages = test.read(1);
        assert_eq!(pages.last(), Some(&"dialogo-mirta-parti"));
    };
    let ways: [&dyn Fn(&mut Test); 3] = [&leave, &take, &refuse];
    for (index, way) in ways.into_iter().enumerate() {
        let mut test = Test::begin();
        way(&mut test);
        assert!(test.game().has_finished("passi"), "way {index}");
        assert_eq!(test.game().sap, 3, "way {index}: nobody goes without Linfa");
        let done = test.heard().sounds.iter().filter(|sound| **sound == Sound::ErrandDone);
        assert_eq!(done.count(), 1);
    }
}

#[test]
fn three_vines_in_a_row_bring_back_the_birds() {
    let mut test = Test::new(learnt(HeroId::Toro));
    test.talk_to(PersonId::Ambra);
    test.read(0);
    for _ in 0..3 {
        test.defeat(EnemyKind::RagnoTessitore);
    }
    assert_eq!(test.errand("rami"), Some((1, 0)));
    let platform = Vec3::new(1.5, 10.0, 0.0);
    test.stand(platform);
    test.swing(0);
    assert_eq!(test.errand("rami"), Some((1, 1)));
    // A rest on a platform is allowed. The same vine again is no other one.
    test.stand(platform);
    test.swing(0);
    test.swing(1);
    assert_eq!(test.errand("rami"), Some((1, 2)));
    // The ground of the forest is not.
    let start = test.places().start;
    test.stand(start);
    assert_eq!(test.errand("rami"), Some((1, 0)));
    for vine in [1, 0] {
        test.swing(vine);
    }
    assert_eq!(test.errand("rami"), Some((1, 2)), "from the first one on");
    // After a defeat he is somewhere else.
    test.0.world_mut().write_message(Respawn);
    test.play(0.1);
    assert_eq!(test.errand("rami"), Some((1, 0)));
    for vine in 0..3 {
        test.swing(vine);
    }
    assert_eq!(test.errand("rami"), Some((2, 0)));
    test.talk_to(PersonId::Ambra);
    test.read(0);
    assert!(test.game().has_finished("rami"));
    assert!(
        ts_rules::boon(test.game()).recharge < 1.0,
        "the feather makes the powers faster"
    );
}

#[test]
fn three_altars_sing_together() {
    let more = |realm: &mut Realm, _: &mut Vines| {
        let ground = |x, z| Vec3::new(x, realm.solids.ground(x, z), z);
        let altars = [ground(25.0, 0.0), ground(-25.0, 0.0), ground(0.0, 30.0)];
        realm.places.altars.extend(altars);
    };
    let mut test = Test::at(learnt(HeroId::Ambra), more);
    let altars = test.places().altars;
    test.stand(altars[1]);
    test.talk_to(PersonId::Iara);
    test.read(0);
    assert_eq!(test.errand("acque"), Some((0, 0)), "nobody has asked for it before");
    test.stand(altars[1]);
    test.stand(altars[0]);
    test.stand(altars[1]);
    assert_eq!(test.errand("acque"), Some((0, 0b011)), "each one counts once");
    test.stand(altars[3]);
    assert_eq!(test.errand("acque"), Some((1, 0)));
    test.talk_to(PersonId::Iara);
    test.read(0);
    assert!(test.game().has_finished("acque"));
    assert_eq!(test.game().sap, 5, "her shell holds two flasks more, and they are full");
}

/// Whoever is already there when he is asked does not have to go away first.
#[test]
fn a_place_counts_as_long_as_the_hero_is_there() {
    let mut test = Test::new(learnt(HeroId::Ambra));
    let altar = test.places().altars[0];
    test.stand(altar);
    test.press(MainAction::Talk(PersonId::Iara));
    test.read(0);
    test.play(0.1);
    assert_eq!(test.errand("acque"), Some((0, 0b1)));

    let works = |realm: &mut Realm, _: &mut Vines| {
        let mut place = realm.places.landmarks[0].clone();
        // A small place within a large one.
        (place.name, place.radius) = ("luogo-cantiere", 5.0);
        realm.places.landmarks.push(place);
    };
    let mut progress = learnt(HeroId::Ambra);
    progress.places_found = vec!["luogo-villaggio".into(), "luogo-cantiere".into()];
    let mut test = Test::at(progress, works);
    test.talk_to(PersonId::Zeno);
    test.read(0);
    for _ in 0..3 {
        test.defeat(EnemyKind::DroneSegatore);
    }
    assert_eq!(test.errand("ferri"), Some((1, 0)));
    let place = test.places().landmarks[1].center;
    test.stand(place);
    assert_eq!(test.errand("ferri"), Some((2, 0)));
}

/// Others look whether the game has changed: the lights of the seeds, the pages of the interface.
#[test]
fn a_game_in_which_nothing_happens_does_not_change() {
    let mut test = Test::begin();
    test.talk_to(PersonId::Mirta);
    test.read(0);
    test.talk_to(PersonId::Toro);
    test.read(0);
    let place = test.places().altars[0];
    test.stand(place);
    test.play(0.2);
    let writes = test.heard().writes;
    test.play(2.0);
    assert_eq!(test.heard().writes, writes);
    test.defeat(EnemyKind::TrollDiFango);
    assert!(test.heard().writes > writes, "nobody would show how many are left");
}

#[test]
fn the_compass_follows_what_the_player_chooses_even_while_the_game_is_paused() {
    let mut test = Test::new(learnt(HeroId::Ambra));
    for who in [PersonId::Toro, PersonId::Iara] {
        test.talk_to(who);
        test.read(0);
    }
    assert_eq!(test.game().follows.as_deref(), Some("acque"));
    test.0.world_mut().resource_mut::<NextState<Phase>>().set(Phase::Paused);
    test.play(0.1);
    for (chosen, follows) in [
        ("campana", Some("campana")),
        (ts_quests::SEEDS, None),
        ("acque", Some("acque")),
    ] {
        test.0.world_mut().write_message(Follow(chosen));
        test.play(0.05);
        assert_eq!(test.game().follows.as_deref(), follows);
        assert_eq!(test.phase(), Phase::Paused);
    }
}

#[test]
fn the_village_dances_when_the_heart_burns_again() {
    let mut progress = learnt(HeroId::Ambra);
    progress.seeds_found = 0b1;
    let mut test = Test::new(progress);
    // Mirta has asked for the lords, and they still live when he plants the seeds.
    for who in [PersonId::Toro, PersonId::Mirta] {
        test.talk_to(who);
        test.read(0);
    }
    assert_eq!(test.errand("signori"), Some((0, 0)));
    test.0.world_mut().resource_mut::<Game>().0.seeds_found = 0b111;
    let heart = test.places().heart;
    test.stand(heart);
    test.press(MainAction::Rekindle);
    // Nobody misses this because of a conversation.
    test.press(MainAction::Talk(PersonId::Mirta));
    assert_eq!((test.phase(), test.page()), (Phase::Running, None));
    test.play(TALE.ending.seconds + 0.2);
    assert_eq!(test.phase(), Phase::Won);
    assert!(test.people().iter().all(|(person, _)| person.does == Does::Dances));
    test.0
        .world_mut()
        .resource_mut::<NextState<Phase>>()
        .set(Phase::Running);
    test.play(12.0);
    // Now every deed counts as done, but nobody has found the bell.
    let banners = &test.heard().banners;
    assert!(!banners.contains(&"avviso-campana"), "{banners:?}");
    test.talk_to(PersonId::Mirta);
    let does = |test: &mut Test, who| test.person(who).0.does;
    assert_eq!(
        does(&mut test, PersonId::Mirta),
        Does::Talks,
        "nobody talks while dancing"
    );
    assert_eq!(does(&mut test, PersonId::Iara), Does::Dances);
    assert_eq!(test.read(0), ["dialogo-mirta-fine-1", "dialogo-mirta-fine-2"]);
    test.talk_to(PersonId::Mirta);
    assert_eq!(
        test.read(3),
        ["dialogo-mirta-signori-attesa"],
        "she still waits for them"
    );
    // Nobody attacks any more, so what is left of a quest needs no fight.
    test.talk_to(PersonId::Toro);
    test.read(0);
    assert!(test.game().has_finished("campana"));
}

/// The acceptance of the quest of the lords: talk, accept, defeat one after the other, return, thanks, with a saved game in the middle.
#[test]
fn the_quest_of_the_lords_from_the_first_word_to_the_feast() {
    // As `ts_enemies` does it: it writes down who has fallen, and `ts_combat` reports the defeat.
    let fall = |test: &mut Test, lord: EnemyKind| {
        test.0.world_mut().resource_mut::<Game>().0.beat(lord);
        test.defeat(lord);
    };
    let mut progress = learnt(HeroId::Toro);
    progress.seeds_found = 0b1;
    let mut test = Test::new(progress);
    test.talk_to(PersonId::Mirta);
    let said = test.read(0);
    assert_eq!(
        (said[0], *said.last().unwrap()),
        ("dialogo-mirta-un-seme", "dialogo-mirta-signori-3")
    );
    assert_eq!(test.errand("signori"), Some((0, 0)));
    assert_eq!(test.game().follows.as_deref(), Some("signori"), "the compass shows it");
    assert!(test.heard().sounds.contains(&Sound::ErrandNew));

    // She has something to say about whom he wants to know more of.
    test.talk_to(PersonId::Mirta);
    let page = test.page().unwrap();
    assert_eq!((page.text, page.answers.len()), ("dialogo-mirta-signori-attesa", 4));
    test.answer(Answer(1));
    assert_eq!(test.page().unwrap().text, "dialogo-mirta-colosso-1");
    assert_eq!(test.read(0), ["dialogo-mirta-colosso-1", "dialogo-mirta-colosso-2"]);

    let first = EnemyKind::ColossoDisboscatore;
    fall(&mut test, first);
    let mut test = test.again();
    test.talk_to(PersonId::Mirta);
    assert_eq!(
        test.read(0),
        ["dialogo-mirta-colosso-dopo-1", "dialogo-mirta-colosso-dopo-2"]
    );
    test.talk_to(PersonId::Mirta);
    assert_eq!(test.page().unwrap().answers.len(), 3, "nobody asks about him any more");
    test.read(2);
    fall(&mut test, EnemyKind::ReDellaFangaia);
    assert!(ts_quests::open(test.game()).any(|open| (open.count, open.of) == (2, 3)));
    fall(&mut test, EnemyKind::Mapinguari);
    assert_eq!(test.errand("signori").unwrap().0, 1, "back to Mirta");

    let before = test.game().clone();
    let does = |test: &mut Test| test.person(PersonId::Iara).0.does;
    test.talk_to(PersonId::Mirta);
    assert_eq!(
        test.read(0),
        ["dialogo-mirta-signori-grazie-1", "dialogo-mirta-signori-grazie-2"]
    );
    assert!(test.game().has_finished("signori"));
    let mut expected = before;
    ts_rules::learn(&mut expected, quest("signori").worth);
    let got = |progress: &Progress| (progress.level, progress.experience);
    assert_eq!(got(test.game()), got(&expected));
    // They dance as she has said, until he goes away again.
    test.play(1.0);
    assert_eq!(does(&mut test), Does::Dances);
    let start = test.places().start;
    test.stand(start + Vec3::X * 100.0);
    test.stand(start);
    assert_eq!(does(&mut test), Does::Stands);
    assert_eq!(does(&mut test.again()), Does::Stands);
}

#[test]
fn whoever_leaves_in_the_middle_of_a_conversation_hears_it_again() {
    let mut test = Test::new(learnt(HeroId::Ambra));
    test.talk_to(PersonId::Toro);
    test.answer(Answer(0));
    test.go(AppState::MainMenu);
    assert_eq!(test.page(), None);
    test.answer(Answer(0));
    test.go(AppState::InGame);
    assert_eq!((test.phase(), test.page()), (Phase::Running, None));
    assert!(test.people().iter().all(|(person, _)| person.does == Does::Stands));
    test.talk_to(PersonId::Toro);
    assert_eq!(test.page().unwrap().text, "dialogo-toro-offerta-1");
}

/// The hero falls in the very step in which a conversation begins. That goes first.
#[test]
fn nobody_talks_to_whoever_has_fallen() {
    let mut test = Test::new(learnt(HeroId::Ambra));
    let world = test.0.world_mut();
    *world.resource_mut::<MainAction>() = MainAction::Talk(PersonId::Toro);
    world.resource_mut::<Intent>().main = true;
    test.0.update();
    let world = test.0.world_mut();
    world.resource_mut::<Intent>().main = false;
    world.resource_mut::<NextState<Phase>>().set(Phase::Fallen);
    test.play(0.1);
    assert_eq!((test.phase(), test.page()), (Phase::Fallen, None));
    assert_eq!(test.person(PersonId::Toro).0.does, Does::Stands);
    // And the other way round: whatever was decided first in a step stays.
    test.0
        .world_mut()
        .resource_mut::<NextState<Phase>>()
        .set(Phase::Running);
    test.play(0.1);
    assert_eq!(test.phase(), Phase::Running);
}
