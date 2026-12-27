use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde::de::IgnoredAny;
use ts_core::{Control, Difficulty, EnemyKind, HeroId, Rng, SEEDS as ALL_SEEDS};
use ts_i18n::{Key, Language, Value, fill_in};

use super::*;
use crate::talk::{Deed, When};

const SKIP: u8 = u8::MAX;
/// What Mirta says when the heart of the forest burns again.
const THANKS: [&str; 2] = ["dialogo-mirta-fine-1", "dialogo-mirta-fine-2"];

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

/// The lords of the zones, in the order of their bits in the saved game.
fn bosses() -> Vec<EnemyKind> {
    EnemyKind::ALL.iter().copied().filter(|kind| kind.is_boss()).collect()
}

/// A lord falls. `ts_enemies` writes it down, and `ts_story` reports it like every other defeat.
fn beat(game: &mut Progress, lord: EnemyKind) -> Vec<News> {
    game.beat(lord);
    happen(game, Event::Defeated(lord.family()))
}

/// A game in which Mirta has asked the hero to defeat the lords.
fn hunting(hero: HeroId) -> Progress {
    let mut game = old_game(hero);
    game.seeds_found = 0b1;
    talk(&mut game, PersonId::Mirta, || 0);
    assert!(is_open(&game, LORDS), "{:?}", game.errands);
    game
}

/// The arenas among which the compass chooses the nearest one.
fn arenas_ahead(game: &Progress) -> Vec<&'static str> {
    let Goal::Places(names, done) = goal(game) else {
        return Vec::new();
    };
    let ahead = names.iter().enumerate().filter(|(lord, _)| done & (1 << lord) == 0);
    ahead.map(|(_, name)| *name).collect()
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
                let lord = bosses().into_iter().find(|lord| !game.has_beaten(*lord));
                news.extend(beat(game, lord.expect("one of them still lives")));
                continue;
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
        Some(What::Lords(_)) => assert!(!arenas_ahead(game).is_empty(), "{leads:?} leads nowhere"),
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
    let names = ["drago", LESSON, "rami", "campana", "acque", "ferri", LORDS];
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
    if rng.chance(0.5) {
        let lord = bosses()[rng.below(3)];
        return beat(game, lord);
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
                    let (texts, more) = talk(&mut game, who, || [0, 0, 0, 1, 2, 3, 7, SKIP][rng.below(8)]);
                    heard.extend(texts);
                    more
                }
                5..=9 => happen(&mut game, something(&mut rng)),
                10 => {
                    follow(
                        &mut game,
                        ["rami", "acque", "passi", LORDS, SEEDS, "drago"][rng.below(6)],
                    );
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
            if quest.name == LORDS && !game.is_won {
                // Mirta speaks of the lords when a seed has been found, and with all of them in his hands he has something better to do.
                match game.seed_count() {
                    0 => game.seeds_found = 0b100,
                    ALL_SEEDS => game.is_won = true,
                    _ => {}
                }
                news.extend(happen(&mut game, Event::Left));
            }
            news.extend(talk(&mut game, quest.giver, || 0).1);
            if quest.name == LORDS {
                // They still live after the ending. If all of them have fallen already, she has only to say thanks.
                let is_over = game.has_finished(LORDS);
                assert_eq!(is_over, game.bosses_defeated == 0b111, "{:?}", game.errands);
                assert!(is_over || is_open(&game, LORDS), "{:?}", game.errands);
                continue;
            }
            // After the ending nobody else needs help any more.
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
            let is_asked = is_here(&game, quest.giver) && (!game.is_won || quest.name == LORDS);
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
    let mut answers = [0, 0, 0, 0, 1, 0].into_iter();
    let said = talk(&mut game, PersonId::Mirta, || answers.next().unwrap()).0;
    assert_eq!(said[..2], THANKS, "she says thanks");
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

/// She speaks of them to whoever comes back with a seed, and takes no for an answer.
#[test]
fn mirta_sends_the_hero_to_the_lords_after_the_first_seed() {
    let mut game = old_game(HeroId::Toro);
    let mirta = PersonId::Mirta;
    assert_eq!(talk(&mut game, mirta, || 0).0, ["dialogo-mirta-cerca"], "first a seed");
    assert!(!is_offered(&game, LORDS));
    for (seeds, first) in [(0b010, "dialogo-mirta-un-seme"), (0b011, "dialogo-mirta-due-semi")] {
        game.seeds_found = seeds;
        assert!(is_offered(&game, LORDS));
        let mut answers = [0, 0, 0, 1, 0].into_iter();
        let (said, news) = talk(&mut game, mirta, || answers.next().unwrap());
        assert_eq!(
            (said[0], *said.last().unwrap()),
            (first, "dialogo-mirta-signori-rinvio")
        );
        assert_eq!((news.len(), is_open(&game, LORDS), goal(&game)), (0, false, Goal::Seed));
    }
    let news = talk(&mut game, mirta, || 0).1;
    assert!(matches!(news[..], [News::Begun(quest)] if quest.name == LORDS));
    assert!(!is_offered(&game, LORDS), "she has asked");
    let now = followed(&game).unwrap();
    assert_eq!((now.quest.name, now.count, now.of), (LORDS, 0, 3));
    assert_eq!(arenas_ahead(&game), data::arenas());
}

/// In whatever order they fall. With two of three beaten it leads to the third one, and then back to her.
#[test]
fn the_compass_leads_to_the_arenas_whose_lord_still_lives() {
    let (bosses, arenas) = (bosses(), data::arenas());
    for [first, second, third] in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        let mut game = hunting(HeroId::Ambra);
        assert_eq!(beat(&mut game, bosses[first]).len(), 0);
        let left = arenas_ahead(&game);
        assert_eq!((left.len(), left.contains(&arenas[first])), (2, false), "{left:?}");
        assert_eq!(followed(&game).unwrap().count, 1);
        assert_eq!(beat(&mut game, bosses[second]).len(), 0);
        assert_eq!(arenas_ahead(&game), [arenas[third]]);
        // Another one of his family is no lord.
        assert_eq!(happen(&mut game, Event::Defeated(bosses[third].family())).len(), 0);
        let news = beat(&mut game, bosses[third]);
        assert!(matches!(news[..], [News::Further(quest)] if quest.name == LORDS));
        assert_eq!(goal(&game), Goal::Person(PersonId::Mirta));
        let (said, news) = talk(&mut game, PersonId::Mirta, || 0);
        assert_eq!(
            said,
            ["dialogo-mirta-signori-grazie-1", "dialogo-mirta-signori-grazie-2"]
        );
        assert_eq!((finished(&news), goal(&game)), (vec![LORDS], Goal::Seed));
    }
}

/// `ts_enemies` writes the bit down in the same step in which `ts_story` hears of the defeat, and nobody says which of the two comes first.
#[test]
fn a_lord_counts_also_if_his_defeat_is_heard_of_first() {
    let mut game = hunting(HeroId::Iara);
    for lord in bosses() {
        assert_eq!(happen(&mut game, Event::Defeated(lord.family())).len(), 0);
        game.beat(lord);
    }
    // This is reported in every step.
    let news = happen(&mut game, Event::Chained(0));
    assert!(matches!(news[..], [News::Further(quest)] if quest.name == LORDS));
    assert_eq!(happen(&mut game, Event::Chained(0)).len(), 0, "once");
}

/// The arenas are in the forest from the beginning, and nobody is told to ask before he goes in.
#[test]
fn whoever_beats_the_lords_without_being_asked_gets_his_thanks_too() {
    let mirta = PersonId::Mirta;
    let bosses = bosses();
    // Some of them: that counts as soon as she asks.
    let mut game = old_game(HeroId::Zeno);
    beat(&mut game, bosses[1]);
    beat(&mut game, bosses[2]);
    assert_eq!(talk(&mut game, mirta, || 0).0, ["dialogo-mirta-cerca"]);
    game.seeds_found = 0b1;
    talk(&mut game, mirta, || 0);
    assert_eq!(followed(&game).unwrap().count, 2);
    assert_eq!(arenas_ahead(&game), [data::arenas()[0]]);
    // All of them, also without a seed, and however he leaves her.
    for (seeds, is_won, answer) in [(0, false, 0), (0b1, false, SKIP), (0b11, false, 0), (0b111, true, SKIP)] {
        let mut game = old_game(HeroId::Zeno);
        (game.seeds_found, game.is_won) = (seeds, is_won);
        for lord in &bosses {
            beat(&mut game, *lord);
        }
        let (said, news) = talk(&mut game, mirta, || answer);
        assert_eq!((said[0], finished(&news)), ("dialogo-mirta-signori-da-te", vec![LORDS]));
        assert!(!talk(&mut game, mirta, || 0).0.contains(&said[0]), "once");
    }
    // The forest has promised that she waits for this news. The seeds in his hands come next.
    let mut game = old_game(HeroId::Zeno);
    (game.seeds_found, game.bosses_defeated) = (0b111, 0b111);
    let (said, news) = talk(&mut game, mirta, || 0);
    assert_eq!((said[0], finished(&news)), ("dialogo-mirta-signori-da-te", vec![LORDS]));
    assert_eq!(talk(&mut game, mirta, || 0).0, ["dialogo-mirta-tre-semi"]);
}

/// What she knows about a lord she says to whoever asks, as long as he lives. When he has fallen she says something about it, once.
#[test]
fn mirta_has_something_to_say_about_every_lord() {
    let mirta = PersonId::Mirta;
    let mut game = hunting(HeroId::Toro);
    let ask = |game: &Progress| Conversation::begin(game, mirta).answers();
    assert_eq!(
        ask(&game),
        [
            "risposta-mapinguari",
            "risposta-colosso",
            "risposta-re",
            "risposta-ciao"
        ]
    );
    let mut told = BTreeSet::new();
    for answer in 0..3 {
        let mut answers = [answer, 0, 0, 0].into_iter();
        let (said, news) = talk(&mut game, mirta, || answers.next().unwrap());
        assert_eq!((said[0], news.len()), ("dialogo-mirta-signori-attesa", 0));
        told.extend(said);
    }
    assert!(told.len() >= 7, "always the same: {told:?}");
    let before = game.clone();
    assert_eq!(talk(&mut game, mirta, || SKIP).1.len(), 0);
    assert_eq!(game, before, "nothing comes of it");

    // Two have fallen before he comes back.
    beat(&mut game, EnemyKind::ReDellaFangaia);
    beat(&mut game, EnemyKind::Mapinguari);
    for first in ["dialogo-mirta-mapinguari-dopo-1", "dialogo-mirta-re-dopo-1"] {
        // He saves in between.
        game = ron::from_str(&ron::to_string(&game).unwrap()).unwrap();
        assert_eq!(talk(&mut game, mirta, || 0).0[0], first);
    }
    assert_eq!(ask(&game), ["risposta-colosso", "risposta-ciao"]);
    assert_eq!((followed(&game).unwrap().count, arenas_ahead(&game).len()), (2, 1));
    // With three seeds in his hands there is something more important, and once after the ending as well.
    game.seeds_found = 0b111;
    assert_eq!(talk(&mut game, mirta, || 0).0, ["dialogo-mirta-tre-semi"]);
    game.is_won = true;
    assert_eq!(talk(&mut game, mirta, || 0).0, THANKS);
    assert_eq!(ask(&game), ["risposta-colosso", "risposta-ciao"]);
}

/// Whoever has been asked for the lords may wake the heart of the forest before all of them have fallen. The first time after that Mirta thanks
/// him for it, whoever has fallen, whether she knows it already, and whether she has asked for them at all.
#[test]
fn mirta_gives_thanks_for_the_heart_also_while_a_lord_lives() {
    let mirta = PersonId::Mirta;
    for fallen in 0..0b1000 {
        for (is_asked, is_told) in [(true, true), (true, false), (false, false)] {
            let mut game = if is_asked {
                hunting(HeroId::Ambra)
            } else {
                old_game(HeroId::Ambra)
            };
            let bosses = bosses().into_iter().enumerate();
            for (_, lord) in bosses.filter(|(bit, _)| fallen & (1 << bit) != 0) {
                beat(&mut game, lord);
                if is_told {
                    talk(&mut game, mirta, || 0);
                }
            }
            (game.seeds_found, game.is_won) = (0b111, true);
            let said = talk(&mut game, mirta, || 0).0;
            assert!(
                THANKS.iter().all(|line| said.contains(line)),
                "fallen: {fallen:03b}, asked: {is_asked}, told: {is_told}: {said:?}"
            );
        }
    }
}

/// Nobody has to hear the thanks for the heart again before each word about the lords, and none of these words is lost by it.
#[test]
fn after_her_thanks_for_the_heart_mirta_speaks_of_the_lords() {
    let mirta = PersonId::Mirta;
    let mut game = hunting(HeroId::Zeno);
    beat(&mut game, EnemyKind::Mapinguari);
    (game.seeds_found, game.is_won) = (0b111, true);
    // Somebody else does not speak for her.
    talk(&mut game, PersonId::Ambra, || SKIP);
    let attends = "dialogo-mirta-signori-attesa";
    for first in [THANKS[0], "dialogo-mirta-mapinguari-dopo-1", attends, attends] {
        assert_eq!(talk(&mut game, mirta, || 0).0[0], first);
        // He saves in between.
        game = ron::from_str(&ron::to_string(&game).unwrap()).unwrap();
    }
    beat(&mut game, EnemyKind::ColossoDisboscatore);
    assert_eq!(talk(&mut game, mirta, || 0).0[0], "dialogo-mirta-colosso-dopo-1");
    beat(&mut game, EnemyKind::ReDellaFangaia);
    let (said, news) = talk(&mut game, mirta, || 0);
    assert_eq!(
        said,
        ["dialogo-mirta-signori-grazie-1", "dialogo-mirta-signori-grazie-2"]
    );
    assert_eq!(finished(&news), [LORDS]);
    assert_eq!(talk(&mut game, mirta, || 0).0, THANKS, "what else is there to say?");
}

#[test]
fn the_story_does_not_need_the_lords() {
    // Nobody has spoken of them.
    let mut game = old_game(HeroId::Ambra);
    for (seeds, leads) in [(0b1, Goal::Seed), (0b11, Goal::Seed), (0b111, Goal::Heart)] {
        game.seeds_found = seeds;
        assert_eq!(goal(&game), leads);
    }
    game.is_won = true;
    assert_eq!((goal(&game), game.errand(LORDS).is_none()), (Goal::None, true));
    // The hero has been asked and goes his own way.
    let mut game = hunting(HeroId::Ambra);
    follow(&mut game, SEEDS);
    game.seeds_found = 0b111;
    assert_eq!(goal(&game), Goal::Heart);
    game.is_won = true;
    assert_eq!(arenas_ahead(&game).len(), 3, "they are all that is left");
}

/// Whoever stays in the forest after the ending finds something to do.
#[test]
fn after_the_ending_mirta_still_asks_for_the_lords() {
    let mut game = old_game(HeroId::Iara);
    (game.seeds_found, game.is_won) = (0b111, true);
    let (said, news) = talk(&mut game, PersonId::Mirta, || 0);
    assert_eq!(said[..2], THANKS);
    assert!(matches!(news[..], [News::Begun(quest)] if quest.name == LORDS));
    let said = talk(&mut game, PersonId::Mirta, || 0).0;
    assert_eq!(said[0], "dialogo-mirta-signori-attesa", "she has said thanks");
    assert_eq!(finished(&work(&mut game)), [LORDS]);
    assert_eq!(talk(&mut game, PersonId::Mirta, || 0).0, THANKS);
    assert_eq!(goal(&game), Goal::None);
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
            let is_about = |when: &When| match when {
                When::Step(known, at) => known.0.name == quest.name && usize::from(*at) == step,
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
            // Whoever skips the rest always finds his answer.
            assert!(
                scene.answers.last().is_none_or(|last| last.when.is_empty()),
                "{scene:?}"
            );
            let conditions = scene.answers.iter().flat_map(|choice| &choice.when);
            for when in scene.when.iter().chain(conditions) {
                match when {
                    When::Step(quest, step) => {
                        assert!(usize::from(*step) < quest.0.tasks.len(), "{scene:?}");
                    }
                    When::Lives(lord) | When::Fell(lord) => assert!(lord.is_boss(), "{scene:?}"),
                    _ => {}
                }
            }
        }
        let (last, before) = person.scenes.split_last().unwrap();
        assert!(last.when.is_empty() && before.iter().all(|scene| !scene.when.is_empty()));
    }
}

/// The forest speaks at his arena, and Mirta in the village.
#[test]
fn every_lord_has_two_or_three_lines_before_and_after_his_fight() {
    let lords = lords();
    assert_eq!(lords.each.len(), bosses().len());
    let is_enough = |lines: usize| (2..=3).contains(&lines);
    let scenes = || people().iter().flat_map(|person| &person.scenes);
    let mut said = BTreeSet::from([lords.mirta_asks, lords.none_left]);
    for (lord, kind) in lords.each.iter().zip(bosses()) {
        assert!(is_enough(lord.before.len()) && is_enough(lord.after.len()), "{kind:?}");
        said.extend(lord.before.iter().chain(&lord.after));
        let mut choices = scenes().flat_map(|scene| &scene.answers);
        let advice = choices.find(|choice| matches!(choice.when[..], [When::Lives(who)] if who == kind));
        assert!(advice.is_some_and(|choice| is_enough(choice.then.len())), "{kind:?}");
        let end = scenes().find(|scene| matches!(scene.when[..], [When::Fell(who)] if who == kind));
        assert!(end.is_some_and(|scene| is_enough(scene.says.len())), "{kind:?}");
    }
    assert_eq!(said.len(), 2 + 4 * 3, "no line is said twice");
    // There is time for two lines, also for whoever comes over the vines. `ts_hud` counts the longest of them as read after 3.6 seconds. If the
    // fight began earlier, the warning would come back after it.
    let swift = 8.0;
    assert!((lords.near - lords.silent) / swift > lords.apart, "{lords:?}");
    assert!(lords.silent / swift > 3.6, "{lords:?}");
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
        let key = Key::find(name).unwrap_or_else(|| panic!("{name} is missing"));
        for language in Language::ALL {
            let line = fill_in(*language, key, &values);
            assert!(line.chars().count() <= most, "{name} is too long: {line}");
            assert!(!line.contains('{'), "{name} asks for a value that nobody gives: {line}");
        }
    };
    let is_about_lords = |line: &str| {
        ["signori", "mapinguari", "colosso", "-re-"]
            .iter()
            .any(|word| line.contains(word))
    };
    for line in lines() {
        fits(line, &[], if is_about_lords(line) { 140 } else { 160 });
    }
    // These are read in the middle of the screen, while he runs.
    let lords = lords();
    let each = lords.each.iter().flat_map(|lord| lord.before.iter().chain(&lord.after));
    for line in each.chain([&lords.mirta_asks, &lords.none_left]) {
        fits(line, &[], 100);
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
        let offers: Vec<_> = scenes()
            .filter(|scene| scene.answers.iter().any(is_offer))
            .map(|scene| {
                let lines = scene.says.iter();
                let words = lines.map(|line| ts_i18n::text(Key::find(line.name()).unwrap()));
                words.collect::<Vec<_>>().join(" ")
            })
            .collect();
        assert_eq!(offers.is_empty(), quest.name == LESSON, "who offers {}?", quest.name);
        for (task, words) in quest
            .tasks
            .iter()
            .flat_map(|task| offers.iter().map(move |words| (task, words)))
        {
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
    // The lords in the order of their bits, as `ts_player` knows them, who leads journeys around their arenas, and `ts_enemies`, who sends them.
    #[derive(Deserialize)]
    struct Hero {
        journey: Journey,
    }
    #[derive(Deserialize)]
    struct Journey {
        lords: Vec<String>,
    }
    let hero: Hero = ron::from_str(include_str!("../../../assets/data/hero.ron")).unwrap();
    assert_eq!(hero.journey.lords, data::arenas());
    let courts = |field: &'static str| {
        let lines = include_str!("../../enemies/src/boss.rs").lines();
        let values = lines.filter_map(move |line| line.trim().strip_prefix(field)?.strip_suffix(','));
        values
            .map(|value| value.trim_matches('"').to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(courts("arena: \"luogo-").len(), 3, "where is `COURTS` now?");
    let arenas: Vec<_> = courts("arena: \"luogo-")
        .iter()
        .map(|place| format!("luogo-{place}"))
        .collect();
    assert_eq!(arenas, data::arenas());
    let names: Vec<_> = bosses().iter().map(|lord| format!("{lord:?}")).collect();
    assert_eq!(courts("lord: EnemyKind::"), names);
    for arena in data::arenas() {
        let place = world.lines().find(|line| line.contains(&format!("name: \"{arena}\"")));
        assert!(
            place.is_some_and(|place| place.contains("role: Arena")),
            "{arena} is no arena"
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
