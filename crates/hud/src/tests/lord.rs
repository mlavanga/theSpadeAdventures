//! The fight with the lord of a zone, and the dots that say of which rank a power is.

// `ts_i18n` looks for words in the code as far as this line.
#[cfg(test)]
use ts_contracts::{BossFight, Means};
use ts_i18n::{Key, key};

use super::*;

const LORDS: [EnemyKind; 3] = [
    EnemyKind::Mapinguari,
    EnemyKind::ColossoDisboscatore,
    EnemyKind::ReDellaFangaia,
];

impl Test {
    /// A lord stands up, so many metres away, and the hero aims at him.
    pub fn rise(&mut self, kind: EnemyKind, distance: f32) -> Entity {
        self.aim_from(distance, Some(kind));
        let lord = self.0.world().resource::<Target>().0.expect("he is there");
        let life = Life {
            now: 1500.0,
            full: 1500.0,
        };
        self.0.world_mut().entity_mut(lord).insert(life);
        self.set(BossFight(Some(lord)));
        lord
    }

    fn hurt(&mut self, enemy: Entity, left: f32, seconds: f32) {
        let mut life = self.0.world_mut().get_mut::<Life>(enemy).expect("he lives");
        life.now = left;
        self.play(seconds);
    }

    fn plate(&self) -> &crate::lord::Plate {
        self.0.world().resource()
    }

    fn is_seen(&self, entity: Entity) -> bool {
        let world = self.0.world();
        let mut parent = Some(entity);
        while let Some(entity) = parent {
            if world.get::<Visibility>(entity) == Some(&Visibility::Hidden) {
                return false;
            }
            parent = world.get::<ChildOf>(entity).map(ChildOf::parent);
        }
        true
    }

    /// How far this bar is filled, in percent.
    fn filled(&self, filling: Entity) -> f32 {
        let shift = self.0.world().get::<UiTransform>(filling).expect("it slides");
        match shift.translation.x {
            Val::Percent(gap) => 100.0 + gap,
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_lord_has_a_wide_bar_with_his_name_and_the_small_one_gives_way() {
    for means in [Means::Keys, Means::Touch] {
        let mut test = Test::new();
        test.set(means);
        let task = test.task().expect("there is something to do");
        test.aim(Some(EnemyKind::RagnoTessitore));
        test.play(0.1);
        let small = test.0.world().resource::<compass::Compass>().target();
        assert!(test.is_seen(small) && !test.is_seen(test.plate().ground()));

        let compass = test.0.world().resource::<compass::Compass>().ground();
        assert!(test.is_seen(compass));

        let lord = test.rise(EnemyKind::Mapinguari, 9.0);
        assert!(test.shows("Mapinguari") && test.is_seen(test.plate().ground()));
        assert!(!test.is_seen(small), "{means:?}: one bar is enough");
        assert!(!test.is_seen(compass), "{means:?}: it would cover his head");
        // It needs the place of the task, and he knows what to do.
        assert!(!test.shows(&task), "{means:?}");
        test.play(1.0);
        let life = test.plate().life();
        assert_eq!(test.filled(life), 100.0);
        // What a series of blows took is seen for a moment.
        test.hurt(lord, 1410.0, 0.4);
        test.hurt(lord, 1350.0, 0.4);
        let ghost = test.plate().ghost();
        assert_eq!((test.filled(life), test.filled(ghost)), (90.0, 100.0));
        test.play(1.0);
        assert_eq!((test.filled(life), test.filled(ghost)), (90.0, 90.0));

        // His spider bites, and the hero turns to it: it is still his fight.
        test.aim(Some(EnemyKind::RagnoTessitore));
        test.play(0.2);
        assert!(!test.is_seen(small) && test.shows("Mapinguari"));
        // Without him the spider has its own bar, and there is a task again.
        test.set(BossFight(None));
        assert!(test.is_seen(small) && !test.is_seen(test.plate().ground()));
        assert!(test.shows(&task) && test.is_seen(compass));
    }
}

#[test]
fn the_bar_of_a_lord_goes_when_he_is_gone() {
    let mut test = Test::new();
    let ground = test.plate().ground();
    let ways: [fn(&mut Test, Entity); 4] = [
        // He has calmed down.
        |test, _| test.set(BossFight(None)),
        // He falls: whoever is defeated is no enemy any longer.
        |test, lord| {
            test.0.world_mut().entity_mut(lord).remove::<Enemy>();
        },
        |test, lord| {
            test.0.world_mut().entity_mut(lord).despawn();
        },
        |test, lord| test.hurt(lord, 0.0, 0.0),
    ];
    for (index, end) in ways.into_iter().enumerate() {
        test.set(BossFight(None));
        let lord = test.rise(EnemyKind::ReDellaFangaia, 6.0);
        test.play(0.5);
        assert!(test.is_seen(ground), "way {index}");
        end(&mut test, lord);
        test.play(0.1);
        assert!(!test.is_seen(ground), "way {index}");
    }
}

#[test]
fn the_bar_of_every_lord_has_a_mark_where_he_changes() {
    let mut test = Test::new();
    for kind in LORDS {
        test.rise(kind, 8.0);
        let below: Vec<f32> = ts_ai::species(kind).phases.iter().map(|phase| phase.below).collect();
        let marks = test.plate().marks();
        let seen: Vec<Val> = marks
            .into_iter()
            .filter(|mark| test.is_seen(*mark))
            .map(|mark| test.0.world().get::<Node>(mark).expect("it has a place").left)
            .collect();
        let wanted: Vec<Val> = below.iter().map(|share| percent(100.0 * share)).collect();
        assert_eq!(seen, wanted, "{kind:?}");
        assert!(!seen.is_empty(), "{kind:?}");
    }
}

/// "Find the three seeds" stood over his head, and his own name came when he had struck twice.
#[test]
fn a_lord_is_announced_at_once_and_the_story_waits_for_his_end() {
    let mut test = Test::new();
    let story = "Ritrova i tre Semi Antichi e riportali alla Grande Ceiba.";
    let (his, end) = (key!("capo-mapinguari-inizio"), key!("capo-mapinguari-fine"));
    test.banner("storia-compito");
    test.play(1.0);
    assert!(test.shows(story));
    // He throws from afar as well.
    test.rise(EnemyKind::Mapinguari, 22.0);
    test.banner(his.name());
    test.play(1.0);
    assert!(test.shows(text(his).as_ref()), "a second later");
    let mut game = test.0.world_mut().resource_mut::<Game>();
    game.0.places_found.push("luogo-radura".into());
    let place = text(Key::find("luogo-radura").expect("it has a name")).into_owned();
    // His fight lasts for minutes.
    for _ in 0..40 {
        test.play(1.0);
        assert!(!test.shows(&place));
    }
    test.set(BossFight(None));
    test.aim(None);
    test.banner(end.name());
    let told = test.comes(16.0, &[text(end).into_owned().leak(), place.leak()]);
    assert_eq!(told.len(), 2, "{told:?}");
}

/// Whoever runs into the arena has not read to the end what he should know before the fight. After it nobody needs that any more.
#[test]
fn a_warning_does_not_come_back_after_the_fight() {
    let warnings = ["storia-mapinguari-prima-1", "storia-mapinguari-prima-2"];
    let words = warnings.map(|name| &*text(Key::find(name).expect("there is one")).into_owned().leak());
    let mut test = Test::new();
    for name in warnings {
        test.banner(name);
    }
    test.play(1.0);
    assert!(test.shows(words[0]));
    test.rise(EnemyKind::Mapinguari, 17.0);
    test.banner("capo-mapinguari-inizio");
    test.play(20.0);
    test.set(BossFight(None));
    test.aim(None);
    let nothing: [&str; 0] = [];
    assert_eq!(test.comes(20.0, &words), nothing);
}

#[test]
fn a_power_carries_as_many_dots_as_its_rank() {
    for means in [Means::Keys, Means::Touch] {
        let mut test = Test::of(HeroId::Ambra);
        test.set(means);
        for (level, wanted) in [(1, 1), (4, 1), (5, 2), (9, 2), (10, 3), (20, 3), (1, 1)] {
            test.game(|game| game.level = level);
            test.play(0.1);
            for (index, id) in HeroId::Ambra.powers().into_iter().enumerate() {
                assert_eq!(ts_arsenal::rank_at(id, level), wanted, "the numbers have changed");
                let dots = match means {
                    Means::Keys => test.0.world().resource::<hands::Hands>().dots(index),
                    Means::Touch => test.0.world().resource::<pads::Pads>().dots(index),
                };
                let seen = dots.into_iter().filter(|dot| test.is_seen(*dot)).count();
                assert_eq!(seen, wanted, "{id:?} at level {level} with {means:?}");
            }
        }
    }
}

/// Whoever feels sick when the picture moves is wounded as often as anybody else.
#[test]
fn the_red_edge_does_not_beat_in_the_calm_view() {
    let beats = |is_calm: bool| {
        let mut test = Test::new();
        test.0.world_mut().resource_mut::<Options>().0.is_calm = is_calm;
        test.hero(|life: &mut Life| life.now = 20.0, 2.0);
        let strength = |test: &mut Test| {
            let world = test.0.world_mut();
            let mut edges = world.query_filtered::<&BackgroundGradient, With<vitals::Edge>>();
            let Some(Gradient::Radial(edge)) = edges.single(world).expect("there is one").0.first() else {
                panic!("it is round");
            };
            edge.stops.last().expect("it has an end").color.alpha()
        };
        let all: Vec<f32> = (0..120)
            .map(|_| {
                test.play(1.0 / 60.0);
                strength(&mut test)
            })
            .collect();
        let (least, most) = (
            all.iter().copied().fold(1.0, f32::min),
            all.iter().copied().fold(0.0, f32::max),
        );
        assert!(least > 0.15, "it is there: {least}");
        most - least
    };
    assert!(beats(false) > 0.1);
    assert_eq!(beats(true), 0.0);
}

/// While the light climbed the great tree, the display still asked to plant the seeds and offered to attack.
#[test]
fn the_end_belongs_to_the_picture() {
    let mut test = Test::new();
    test.banner("storia-cuore");
    test.play(1.0);
    let compass = test.0.world().resource::<compass::Compass>().ground();
    let (line, _) = test.0.world().resource::<crate::task::Line>().parts();
    assert!(test.is_seen(compass) && test.is_seen(line));
    test.set(ts_contracts::Finale(true));
    assert!(!test.is_seen(compass) && !test.is_seen(line), "nothing is left to do");
    let world = test.0.world_mut();
    let mut texts = world.query::<(Entity, &Text)>();
    let words = text(key!("storia-cuore"));
    let (story, _) = texts
        .iter(world)
        .find(|(_, text)| text.0 == words)
        .expect("the story goes on");
    assert!(test.is_seen(story));
    // Whoever stays in the forest sees it all again.
    test.set(ts_contracts::Finale(false));
    assert!(test.is_seen(compass) && test.is_seen(line));
}
