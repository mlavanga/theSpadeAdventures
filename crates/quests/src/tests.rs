use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde::de::IgnoredAny;
use ts_core::{Control, Difficulty, EnemyKind, HeroId, Rng, SEEDS as ALL_SEEDS};
use ts_i18n::{Key, Value, fill};

use super::*;
use crate::talk::Deed;

const SKIP: u8 = u8::MAX;

/// A game that has just begun.
fn new_game(hero: HeroId) -> Progress {
    let mut game = Progress::new(hero, Difficulty::Facile, 1);
    begin(&mut game);
    game
}

/// One that goes on without the first lesson.
fn old_game(hero: HeroId) -> Progress {
    let mut game = Progress::new(hero, Difficulty::Facile, 1);
    game.errands = vec![errand(LESSON, Errand::DONE, 0)];
    game
}

fn errand(name: &str, step: u8, count: u32) -> Errand {
    Errand {
        name: name.into(),
        step,
        count,
    }
}

/// Talks to somebody until it is over. What was said, and what came of it.
fn talk(game: &mut Progress, who: PersonId, mut answer: impl FnMut() -> u8) -> (Vec<&'static str>, Vec<News>) {
    let mut talk = Conversation::begin(game, who);
    let mut heard = vec![talk.text()];
    for _ in 0..1000 {
        assert!(!talk.answers().is_empty());
        if let Some(news) = talk.answer(game, answer()) {
            return (heard, news);
        }
        if heard.last() != Some(&talk.text()) {
            heard.push(talk.text());
        }
    }
    panic!("{who:?} never stops talking: {heard:?}");
}

/// The names of the quests that have been finished.
fn finished(news: &[News]) -> Vec<&'static str> {
    let names = news.iter().filter_map(|news| match news {
        News::Finished(quest) => Some(quest.name),
        _ => None,
    });
    names.collect()
}

/// Does what the open quests ask for, and nothing else.
fn work(game: &mut Progress) -> Vec<News> {
    let mut news = Vec::new();
    for _ in 0..500 {
        let Some(now) = open(game).next() else { return news };
        let is_fight = matches!(now.what(), What::Defeat(..));
        assert!(!is_fight || !game.is_won, "after the ending nobody attacks any more");
        let event = match now.what() {
            What::Talk => {
                news.extend(talk(game, now.quest.giver, || 0).1);
                continue;
            }
            What::Climb => Event::Climbed,
            What::Swing => Event::Swung,
            What::Cast(slot) => Event::Cast(slot),
            What::Defeat(family, _) => Event::Defeated(family),
            What::Chain(_) => Event::Chained(now.count + 1),
            What::Altars(_) => {
                let bits = game.errand(now.quest.name).unwrap().count;
                Event::Rested(bits.trailing_ones() as usize)
            }
            What::Reach(place) => Event::At(place),
            What::Lords(_) => {
                game.bosses_defeated = 0b111;
                Event::Defeated(Family::Troll)
            }
        };
        news.extend(happen(game, event));
    }
    panic!("the quests never end: {:?}", game.errands);
}

/// Every text that somebody can say.
fn lines() -> BTreeSet<&'static str> {
    let scenes = people().iter().flat_map(|person| &person.scenes);
    let lines = scenes.flat_map(|scene| {
        let replies = scene.answers.iter().flat_map(|choice| &choice.then);
        scene.says.iter().chain(replies)
    });
    lines.map(|line| line.name()).collect()
}

/// Whatever is true at any moment of any game.
fn check(game: &Progress) {
    for who in PersonId::ALL.iter().filter(|who| is_here(game, **who)) {
        let talk = Conversation::begin(game, *who);
        assert!(Key::find(talk.text()).is_some() && !talk.answers().is_empty());
    }
    for open in open(game) {
        assert!(open.task < open.quest.tasks.len() && open.count < open.of, "{open:?}");
        assert!(is_here(game, open.quest.giver), "{open:?}");
    }
    let shown = followed(game);
    let leads = goal(game);
    match shown.map(|open| open.what()) {
        Some(What::Cast(_)) => assert_eq!(leads, Goal::None),
        Some(_) => assert_ne!(leads, Goal::None, "{:?}", game.errands),
        None => {
            assert_eq!(leads == Goal::None, game.is_won);
            assert!(
                !game.is_won || open(game).next().is_none(),
                "{:?} is left",
                game.errands
            );
        }
    }
}

/// What another version of the game may have saved.
fn strange(rng: &mut Rng) -> Vec<Errand> {
    let names = ["drago", LESSON, "rami", "campana", "acque", "ferri"];
    let counts = [0, 1, 2, 0b101, u32::MAX];
    (0..rng.below(9))
        .map(|_| {
            let name = names[rng.below(names.len())];
            errand(name, rng.below(12) as u8, counts[rng.below(counts.len())])
        })
        .collect()
}

fn something(rng: &mut Rng) -> Event {
    match rng.below(9) {
        0 => Event::Climbed,
        1 => Event::Swung,
        2 => Event::Cast(rng.below(2) as u8),
        3 | 4 => Event::Defeated(Family::ALL[rng.below(Family::ALL.len())]),
        5 => Event::Chained(rng.below(5) as u32),
        6 => Event::Rested(rng.below(40)),
        7 => Event::At(["luogo-cantiere", "luogo-tana"][rng.below(2)]),
        _ if rng.chance(0.1) => Event::Left,
        _ => Event::Climbed,
    }
}

/// The story goes on beside the quests.
fn go_on(game: &mut Progress, rng: &mut Rng) -> Vec<News> {
    if rng.chance(0.3) {
        game.beat(EnemyKind::Mapinguari);
    }
    if game.seed_count() < ALL_SEEDS {
        game.seeds_found |= 1 << game.seed_count();
        return happen(game, Event::Left);
    }
    game.is_won = true;
    Vec::new()
}

#[test]
fn whatever_happens_somebody_has_something_to_say_and_every_quest_comes_to_its_end() {
    let mut rng = Rng::new(20_061_224, "walks");
    let mut heard = BTreeSet::new();
    let mut asked = BTreeSet::new();
    let mut late = 0;
    for _ in 0..2000 {
        let hero = HeroId::ALL[rng.below(HeroId::ALL.len())];
        let here: Vec<_> = PersonId::ALL
            .iter()
            .copied()
            .filter(|who| who.hero() != Some(hero))
            .collect();
        let mut game = new_game(hero);
        let mut has_chosen = rng.chance(0.2);
        if has_chosen {
            (game.errands, game.follows) = (strange(&mut rng), Some("drago".into()));
            begin(&mut game);
        }
        let mut news = Vec::new();
        for _ in 0..rng.below(90) {
            let more = match rng.below(12) {
                0..=4 => {
                    let who = here[rng.below(here.len())];
                    let (texts, more) = talk(&mut game, who, || [0, 0, 0, 1, 7, SKIP][rng.below(6)]);
                    heard.extend(texts);
                    more
                }
                5..=9 => happen(&mut game, something(&mut rng)),
                10 => {
                    follow(&mut game, ["rami", "acque", "passi", SEEDS, "drago"][rng.below(5)]);
                    has_chosen = true;
                    Vec::new()
                }
                _ => go_on(&mut game, &mut rng),
            };
            // The first lesson keeps the compass unless the player chooses something else, and in the end it goes to the story.
            let is_shown = followed(&game).is_some_and(|open| open.quest.name == LESSON);
            assert!(is_shown || has_chosen || !is_open(&game, LESSON), "{:?}", game.follows);
            let has_ended = finished(&more).contains(&LESSON);
            assert!(!has_ended || game.follows.is_none(), "{:?}", game.follows);
            news.extend(more);
            asked.extend(open(&game).map(|open| open.says()));
            check(&game);
        }
        // From here somebody finishes everything that this hero can be asked for.
        for quest in quests().iter().filter(|quest| quest.giver.hero() != Some(hero)) {
            if game.has_finished(quest.name) || is_open(&game, quest.name) {
                late += usize::from(game.is_won && is_open(&game, quest.name));
                continue;
            }
            assert_ne!(quest.name, LESSON, "it begins with the game");
            news.extend(talk(&mut game, quest.giver, || 0).1);
            // After the ending nobody needs help any more.
            assert_eq!(is_open(&game, quest.name), !game.is_won, "{}", quest.name);
        }
        news.extend(work(&mut game));
        check(&game);
        assert_eq!(open(&game).count(), 0);
        assert!(followed(&game).is_none(), "the compass goes back to the story");
        for quest in quests() {
            let times = finished(&news).iter().filter(|name| **name == quest.name).count();
            assert_eq!(
                times,
                usize::from(game.has_finished(quest.name)),
                "rewarded once: {}",
                quest.name
            );
            assert!(is_settled(&game, quest.name), "{}", quest.name);
            let is_asked = is_here(&game, quest.giver) && !game.is_won;
            assert!(!is_asked || game.has_finished(quest.name), "{}", quest.name);
        }
    }
    assert!(late > 300, "the game was won in between {late} times");
    // What nobody ever gets to hear or to do would be superfluous.
    assert_eq!(lines().difference(&heard).collect::<Vec<_>>(), Vec::<&&str>::new());
    let tasks = quests()
        .iter()
        .flat_map(|quest| quest.tasks.iter().map(|task| task.says));
    assert_eq!(
        tasks.filter(|says| !asked.contains(says)).collect::<Vec<_>>(),
        Vec::<&str>::new()
    );
}

#[test]
fn the_first_lesson_leads_from_mirta_up_into_the_trees_and_back() {
    let mut game = new_game(HeroId::Ambra);
    let mirta = PersonId::Mirta;
    assert_eq!((goal(&game), is_open(&game, LESSON)), (Goal::Person(mirta), true));
    let (said, news) = talk(&mut game, mirta, || 0);
    assert_eq!((said.len(), said[0]), (4, "dialogo-mirta-inizio-1"));
    assert!(matches!(news[..], [News::Further(quest)] if quest.name == LESSON));
    for (event, leads) in [
        (Event::Climbed, Goal::Ladder),
        (Event::Swung, Goal::Vine),
        (Event::Cast(0), Goal::None),
        (Event::Cast(1), Goal::None),
    ] {
        assert_eq!(goal(&game), leads);
        assert_eq!(happen(&mut game, Event::Defeated(Family::Troll)).len(), 0, "not this");
        assert_eq!(happen(&mut game, event).len(), 1, "{event:?}");
    }
    assert_eq!(goal(&game), Goal::Person(mirta));
    let (said, news) = talk(&mut game, mirta, || 0);
    assert_eq!(said[1], "dialogo-mirta-linfa", "what she gives");
    assert_eq!(finished(&news), [LESSON]);
    assert_eq!((goal(&game), followed(&game).is_none()), (Goal::Seed, true));
    assert_eq!(talk(&mut game, mirta, || 0).0, ["dialogo-mirta-cerca"]);
}

#[test]
fn whoever_knows_the_game_skips_the_lesson() {
    let mut game = new_game(HeroId::Toro);
    let mut answers = [0, 0, 0, 1, 0, 0, 0].into_iter();
    let (said, news) = talk(&mut game, PersonId::Mirta, || answers.next().unwrap());
    let gift = ["dialogo-mirta-salta", "dialogo-mirta-linfa", "dialogo-mirta-parti"];
    assert_eq!(said[4..], gift);
    assert_eq!((finished(&news), news.len()), (vec![LESSON], 1));
    assert_eq!(goal(&game), Goal::Seed);
    begin(&mut game);
    assert!(game.has_finished(LESSON), "once in a game");
    // Or he just goes his own way.
    let mut game = new_game(HeroId::Toro);
    assert_eq!(finished(&happen(&mut game, Event::Left)), [LESSON]);
    assert_eq!((goal(&game), happen(&mut game, Event::Left).len()), (Goal::Seed, 0));
}

/// The guardians stand around Mirta, so many a player talks to one of them first. What he accepts there waits until the lesson is over.
#[test]
fn the_first_lesson_keeps_the_compass_until_it_ends() {
    let early = || {
        let mut game = new_game(HeroId::Iara);
        let news = talk(&mut game, PersonId::Ambra, || 0).1;
        assert!(matches!(news[..], [News::Begun(quest)] if quest.name == "rami"));
        game
    };
    let mut game = early();
    assert_eq!(goal(&game), Goal::Person(PersonId::Mirta));
    talk(&mut game, PersonId::Mirta, || 0);
    for (event, leads) in [
        (Event::Climbed, Goal::Ladder),
        (Event::Swung, Goal::Vine),
        (Event::Cast(0), Goal::None),
        (Event::Cast(1), Goal::None),
    ] {
        assert_eq!((goal(&game), followed(&game).unwrap().quest.name), (leads, LESSON));
        happen(&mut game, event);
    }
    assert_eq!(goal(&game), Goal::Person(PersonId::Mirta));
    let (said, news) = talk(&mut game, PersonId::Mirta, || 0);
    assert_eq!(
        (said.last(), finished(&news)),
        (Some(&"dialogo-mirta-parti"), vec![LESSON])
    );
    assert_eq!(goal(&game), Goal::Seed, "she says that the golden sign leads there");
    // From now on it shows what he accepts.
    talk(&mut game, PersonId::Toro, || 0);
    assert_eq!(goal(&game), Goal::Place("luogo-fangaia"));

    // However it ends, and also if he has chosen another quest meanwhile.
    let ends: [(&str, fn(&mut Progress) -> Vec<News>); 3] = [
        ("he comes back to her", |game| {
            talk(game, PersonId::Mirta, || 0);
            for event in [Event::Climbed, Event::Swung, Event::Cast(0), Event::Cast(1)] {
                happen(game, event);
            }
            talk(game, PersonId::Mirta, || 0).1
        }),
        ("he can do all that", |game| {
            let mut answers = [0, 0, 0, 1, SKIP].into_iter();
            talk(game, PersonId::Mirta, || answers.next().unwrap()).1
        }),
        ("he goes his own way", |game| happen(game, Event::Left)),
    ];
    for (how, end) in ends {
        for has_chosen in [false, true] {
            let mut game = early();
            if has_chosen {
                follow(&mut game, "rami");
                assert_eq!(goal(&game), Goal::Place("luogo-tana"));
            }
            assert_eq!(finished(&end(&mut game)), [LESSON], "{how}");
            let now = (goal(&game), is_open(&game, "rami"));
            assert_eq!(now, (Goal::Seed, true), "{how}, has chosen: {has_chosen}");
        }
    }
}

#[test]
fn esc_skips_the_words_and_nothing_else() {
    // Mirta still wants to see how he climbs.
    let mut game = new_game(HeroId::Iara);
    let (said, news) = talk(&mut game, PersonId::Mirta, || SKIP);
    assert_eq!((said.len(), news.len(), goal(&game)), (1, 1, Goal::Ladder));
    // Nobody accepts a quest that he has not read.
    assert_eq!(talk(&mut game, PersonId::Ambra, || SKIP).1.len(), 0);
    assert!(!is_open(&game, "rami"));
    // An answer that was chosen counts, and so does a gift.
    let mut answers = [0, 0, 0, 1, SKIP].into_iter();
    let mut game = new_game(HeroId::Iara);
    let news = talk(&mut game, PersonId::Mirta, || answers.next().unwrap()).1;
    assert_eq!(finished(&news), [LESSON]);
    game.errands.push(errand("rami", 2, 0));
    assert_eq!(finished(&talk(&mut game, PersonId::Ambra, || SKIP).1), ["rami"]);
}

#[test]
fn a_quest_is_accepted_followed_and_finished() {
    let mut game = old_game(HeroId::Toro);
    let news = talk(&mut game, PersonId::Ambra, || 0).1;
    assert!(matches!(news[..], [News::Begun(quest)] if quest.name == "rami"));
    assert_eq!(
        (followed(&game).unwrap().quest.name, goal(&game)),
        ("rami", Goal::Place("luogo-tana"))
    );
    assert_eq!(happen(&mut game, Event::Defeated(Family::Robot)).len(), 0);
    for count in 1..3 {
        assert_eq!(happen(&mut game, Event::Defeated(Family::Mostro)).len(), 0);
        let now = followed(&game).unwrap();
        assert_eq!((now.count, now.of), (count, 3));
    }
    assert_eq!(happen(&mut game, Event::Defeated(Family::Mostro)).len(), 1);
    // The ground of the forest breaks the chain.
    for vines in [1, 2, 0, 1, 2] {
        assert_eq!(happen(&mut game, Event::Chained(vines)).len(), 0);
        assert_eq!((goal(&game), followed(&game).unwrap().count), (Goal::Vine, vines));
    }
    assert_eq!(happen(&mut game, Event::Chained(3)).len(), 1);
    assert_eq!(
        (goal(&game), is_settled(&game, "rami")),
        (Goal::Person(PersonId::Ambra), false)
    );
    assert_eq!(finished(&talk(&mut game, PersonId::Ambra, || 0).1), ["rami"]);
    assert_eq!((goal(&game), is_settled(&game, "rami")), (Goal::Seed, true));
    assert_eq!(talk(&mut game, PersonId::Ambra, || 0).0, ["dialogo-ambra-dopo"]);
}

#[test]
fn only_different_altars_count_and_the_compass_leads_to_the_others() {
    let mut game = old_game(HeroId::Zeno);
    talk(&mut game, PersonId::Iara, || 0);
    for (altar, bits, count) in [(2, 0b100, 1), (2, 0b100, 1), (0, 0b101, 2), (99, 0b101, 2)] {
        assert_eq!(happen(&mut game, Event::Rested(altar)).len(), 0);
        assert_eq!(
            (goal(&game), followed(&game).unwrap().count),
            (Goal::Altars(bits), count)
        );
    }
    assert_eq!(happen(&mut game, Event::Rested(31)).len(), 1);
    assert_eq!(goal(&game), Goal::Person(PersonId::Iara));
}

#[test]
fn the_player_chooses_what_the_compass_shows() {
    let mut game = old_game(HeroId::Ambra);
    talk(&mut game, PersonId::Toro, || 0);
    talk(&mut game, PersonId::Iara, || 0);
    assert_eq!(goal(&game), Goal::Altars(0), "the last one");
    follow(&mut game, "campana");
    assert_eq!(goal(&game), Goal::Place("luogo-fangaia"));
    for unknown in ["drago", "rami", "ferri", LESSON] {
        follow(&mut game, unknown);
        assert_eq!(game.follows.as_deref(), Some("campana"), "{unknown} is not open");
    }
    // One event counts for every quest, also for one that is not shown.
    happen(&mut game, Event::Rested(1));
    assert_eq!(open(&game).map(|open| open.count).collect::<Vec<_>>(), [0, 1]);
    follow(&mut game, SEEDS);
    assert_eq!((goal(&game), game.follows.is_none()), (Goal::Seed, true));
}

#[test]
fn after_the_ending_nobody_has_to_look_for_enemies() {
    let mut game = old_game(HeroId::Iara);
    talk(&mut game, PersonId::Toro, || 0);
    talk(&mut game, PersonId::Zeno, || 0);
    talk(&mut game, PersonId::Ambra, || 0);
    (game.seeds_found, game.is_won) = (0b111, true);
    let tasks: Vec<_> = open(&game).map(|open| open.what()).collect();
    assert_eq!(tasks, [What::Chain(3), What::Talk, What::Reach("luogo-cantiere")]);
    assert_eq!(goal(&game), Goal::Vine);
    // The machines are silent, except the one that Zeno still wants to switch off himself.
    assert!(!is_settled(&game, "ferri") && is_settled(&game, "acque"));
    assert_eq!(finished(&talk(&mut game, PersonId::Toro, || 0).1), ["campana"]);
    assert_eq!(talk(&mut game, PersonId::Mirta, || 0).0.len(), 2, "she says thanks");
    // The next one of those that are left: the story has nothing more to show.
    assert_eq!(finished(&work(&mut game)), ["rami", "ferri"]);
    assert_eq!((goal(&game), is_settled(&game, "ferri")), (Goal::None, true));
}

/// Whoever gets to the Ceiba has followed the story, and that has nothing more to show.
#[test]
fn after_the_ending_the_compass_shows_what_is_left() {
    let mut game = old_game(HeroId::Iara);
    talk(&mut game, PersonId::Ambra, || 0);
    talk(&mut game, PersonId::Toro, || 0);
    follow(&mut game, SEEDS);
    game.seeds_found = 0b111;
    assert_eq!((goal(&game), followed(&game).is_none()), (Goal::Heart, true));
    game.is_won = true;
    let shown = |game: &Progress| (followed(game).map(|open| open.quest.name), goal(game));
    assert_eq!(shown(&game), (Some("rami"), Goal::Vine));
    happen(&mut game, Event::Climbed);
    assert_eq!(shown(&game), (Some("rami"), Goal::Vine), "and it stays");
    // The player can still choose, and then it goes on with the rest.
    follow(&mut game, "campana");
    assert_eq!(shown(&game), (Some("campana"), Goal::Person(PersonId::Toro)));
    assert_eq!(finished(&talk(&mut game, PersonId::Toro, || 0).1), ["campana"]);
    assert_eq!(shown(&game), (Some("rami"), Goal::Vine));
    assert_eq!(finished(&work(&mut game)), ["rami"]);
    assert_eq!(shown(&game), (None, Goal::None));
}

#[test]
fn a_lord_counts_whenever_he_was_beaten() {
    let lords = What::Lords(3);
    let mut game = old_game(HeroId::Iara);
    game.beat(EnemyKind::ReDellaFangaia);
    assert_eq!((lords.done(0, &game), lords.of()), (1, 3));
    game.beat(EnemyKind::ReDellaFangaia);
    game.beat(EnemyKind::Mapinguari);
    game.is_won = true;
    assert_eq!(lords.done(0, &game), 2, "they still live after the ending");
    game.beat(EnemyKind::ColossoDisboscatore);
    assert!(lords.is_done(0, &game));
}

/// The quest of the hero himself does not exist, and the forest looks as if it was done.
#[test]
fn nobody_meets_himself() {
    let mut game = old_game(HeroId::Ambra);
    assert!(!is_here(&game, PersonId::Ambra));
    assert!(is_here(&game, PersonId::Toro) && is_here(&game, PersonId::Mirta));
    assert!(is_settled(&game, "rami") && !is_settled(&game, "campana"));
    assert!(!is_settled(&game, "drago"));
    game.errands.push(errand("rami", 0, 0));
    assert_eq!(open(&game).count(), 0);
}

/// Another version of the game may have written it.
#[test]
fn what_nobody_knows_is_passed_over() {
    let mut game = old_game(HeroId::Toro);
    game.errands = vec![
        errand("drago", 3, 2),
        errand("rami", 40, u32::MAX),
        errand("acque", 0, u32::MAX),
        errand("ferri", 0, u32::MAX),
        errand("ferri", 2, 0),
        errand(LESSON, 6, 1),
    ];
    let before = game.errands[0].clone();
    for follows in ["drago", "rami", LESSON] {
        game.follows = Some(follows.into());
        assert_eq!((followed(&game).is_none(), goal(&game)), (true, Goal::Seed));
    }
    check(&game);
    let names: Vec<_> = open(&game).map(|open| (open.quest.name, open.task)).collect();
    assert_eq!(names, [("acque", 1), ("ferri", 1)], "what has been counted is enough");
    for event in [
        Event::Rested(usize::MAX),
        Event::Chained(u32::MAX),
        Event::Left,
        Event::Climbed,
    ] {
        happen(&mut game, event);
        check(&game);
    }
    // Ambra asks again, and it begins anew.
    let news = talk(&mut game, PersonId::Ambra, || 0).1;
    assert!(matches!(news[..], [News::Begun(quest)] if quest.name == "rami"));
    assert_eq!(game.errand("rami"), Some(&errand("rami", 0, 0)));
    assert_eq!(finished(&work(&mut game)).len(), 3);
    assert_eq!(game.errand("drago"), Some(&before), "kept for whoever knows it");
    // So does the lesson when a game starts in which no seed was found.
    begin(&mut game);
    assert_eq!(
        (followed(&game).unwrap().task, goal(&game)),
        (0, Goal::Person(PersonId::Mirta))
    );
}

#[test]
fn the_compass_leads_through_the_main_story() {
    let mut progress = Progress::new(HeroId::Ambra, Difficulty::Facile, 1);
    assert_eq!(goal(&progress), Goal::Seed);
    progress.seeds_found = 0b111;
    assert_eq!(goal(&progress), Goal::Heart);
    progress.is_won = true;
    assert_eq!(goal(&progress), Goal::None);
}

#[test]
fn the_data_fit_together() {
    let names: BTreeSet<_> = quests().iter().map(|quest| quest.name).collect();
    assert_eq!(names.len(), quests().len());
    assert!(!names.contains(SEEDS), "the main story is not stored");
    for quest in quests() {
        assert_eq!(
            quest.tasks.last().map(|task| task.what),
            Some(What::Talk),
            "{}: he says thanks",
            quest.name
        );
        assert!(quest.worth > 0 && quest.tasks.iter().all(|task| task.what.of() > 0));
        let giver = people().iter().find(|person| person.id == quest.giver).unwrap();
        for (step, task) in quest.tasks.iter().enumerate() {
            let is_about = |when: &talk::When| match when {
                talk::When::Step(known, at) => known.0.name == quest.name && usize::from(*at) == step,
                _ => false,
            };
            let knows = giver.scenes.iter().any(|scene| scene.when.iter().any(is_about));
            assert!(knows, "{:?} has nothing to say about {}", giver.id, task.says);
            if let What::Lords(lords) = task.what {
                assert!(data::arenas().len() >= lords as usize, "where do they live?");
            }
        }
    }
    let ids: Vec<_> = people().iter().map(|person| person.id).collect();
    assert_eq!(ids, PersonId::ALL);
    let place = |person: &Villager| {
        let (right, ahead) = person.turn.to_radians().sin_cos();
        [person.away * right, person.away * ahead]
    };
    for (index, person) in people().iter().enumerate() {
        // On the free ground of the village, and one can stand before each of them alone.
        assert!((3.0..8.0).contains(&person.away) && (-180.0..=180.0).contains(&person.turn));
        for other in &people()[..index] {
            let ([x, y], [u, v]) = (place(person), place(other));
            assert!((x - u).hypot(y - v) > 4.0, "{:?} and {:?}", person.id, other.id);
        }
        for scene in &person.scenes {
            assert!(!scene.says.is_empty(), "{scene:?}");
            let is_answer = |esc: &data::Text| scene.answers.iter().any(|choice| choice.says.name() == esc.name());
            assert!(scene.esc.as_ref().is_none_or(is_answer), "{scene:?}");
            for when in &scene.when {
                if let talk::When::Step(quest, step) = when {
                    assert!(usize::from(*step) < quest.0.tasks.len(), "{scene:?}");
                }
            }
        }
        let (last, before) = person.scenes.split_last().unwrap();
        assert!(last.when.is_empty() && before.iter().all(|scene| !scene.when.is_empty()));
    }
}

#[test]
fn every_line_fits_on_its_page_and_gets_all_its_values() {
    // No hero has a longer name, and hardly a key.
    let usual = || {
        let keys = Control::ALL
            .iter()
            .map(|control| (control.key(), "Maiusc destro".into()));
        keys.chain([("nome", "Ambra".into())])
    };
    let fits = |name: &str, more: &[(&'static str, Value<'static>)], most: usize| {
        let values: Vec<_> = usual().chain(more.iter().cloned()).collect();
        let line = fill(Key::find(name).unwrap_or_else(|| panic!("{name} is missing")), &values);
        assert!(line.chars().count() <= most, "{name} is too long: {line}");
        assert!(!line.contains('{'), "{name} asks for a value that nobody gives: {line}");
    };
    for line in lines() {
        fits(line, &[], 160);
    }
    let answers = people()
        .iter()
        .flat_map(|person| &person.scenes)
        .flat_map(|scene| &scene.answers);
    for answer in answers {
        fits(answer.says.name(), &[], 40);
    }
    for quest in quests() {
        fits(quest.title, &[], 32);
        for task in &quest.tasks {
            fits(task.says, &[("fatti", 2.into()), ("tutti", 3.into())], 64);
        }
        if let Some(gift) = quest.gift {
            fits(gift, &[], 32);
            fits(
                &format!("{gift}-effetto"),
                &[("parte", 15.into()), ("fiale", 2.into())],
                80,
            );
        }
    }
}

/// Whoever changes a number in `quests.ron` changes what the giver says as well.
#[test]
fn the_giver_names_the_numbers() {
    const NUMBERS: [&str; 6] = ["zero", "uno", "due", "tre", "quattro", "cinque"];
    let scenes = || people().iter().flat_map(|person| &person.scenes);
    for quest in quests() {
        let is_offer = |choice: &talk::Choice| matches!(choice.does, Deed::Accept(asked) if asked.0.name == quest.name);
        let Some(offer) = scenes().find(|scene| scene.answers.iter().any(is_offer)) else {
            assert_eq!(quest.name, LESSON, "nobody offers {}", quest.name);
            continue;
        };
        let words = offer
            .says
            .iter()
            .map(|line| ts_i18n::text(Key::find(line.name()).unwrap()));
        let words = words.collect::<Vec<_>>().join(" ");
        for task in &quest.tasks {
            let what = match task.what {
                What::Defeat(Family::Mostro, _) => "Mostri",
                What::Defeat(Family::Robot, _) => "Robot",
                What::Defeat(Family::Troll, _) => "Troll",
                What::Chain(_) => "liane",
                What::Altars(_) => "Altari",
                What::Lords(_) => "Signori",
                _ => continue,
            };
            let asks = format!("{} {what}", NUMBERS[task.what.of() as usize]);
            assert!(
                words.to_lowercase().contains(&asks.to_lowercase()),
                "{}: {asks}? {words}",
                quest.name
            );
        }
    }
}

/// What other data files say about the same things.
#[test]
fn the_other_data_agree() {
    #[derive(Deserialize)]
    struct Encounters {
        homes: BTreeMap<Family, String>,
    }
    #[derive(Deserialize)]
    struct Rules {
        gifts: BTreeMap<String, IgnoredAny>,
    }
    let encounters: Encounters = ron::from_str(include_str!("../../../assets/data/encounters.ron")).unwrap();
    let world = include_str!("../../../assets/data/world.ron");
    for family in Family::ALL {
        let home = data::home(*family);
        assert_eq!(home, encounters.homes.get(family).map(String::as_str), "{family:?}");
    }
    let places = quests()
        .iter()
        .flat_map(|quest| &quest.tasks)
        .filter_map(|task| match task.what {
            What::Reach(place) => Some(place),
            _ => None,
        });
    let homes = Family::ALL.iter().filter_map(|family| data::home(*family));
    for place in places.chain(homes).chain(data::arenas().iter().copied()) {
        assert!(
            world.contains(&format!("name: \"{place}\"")),
            "the forest has no {place}"
        );
    }
    // A gift without a value would do nothing, and nobody would show it.
    let rules: Rules = ron::from_str(include_str!("../../../assets/data/rules.ron")).unwrap();
    let mut given: Vec<_> = quests()
        .iter()
        .filter(|quest| quest.gift.is_some())
        .map(|quest| quest.name)
        .collect();
    given.sort_unstable();
    assert_eq!(given, rules.gifts.keys().collect::<Vec<_>>());
}
