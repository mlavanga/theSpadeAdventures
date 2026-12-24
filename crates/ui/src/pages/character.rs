//! The sheet of the hero. On the left what he is and carries, on the right what he was asked to do and what he got for it.

use bevy::prelude::*;
use ts_core::{Control, PersonId, Progress, SEEDS, Settings};
use ts_i18n::{Key, fill, key, names, text};
use ts_rules::Gift;

use super::{
    Facts, Parent, Slide, bar, caption, choice, column, effect, heading, hints, label_of, page, plate, row, say, shade,
    sign, skill,
};
use crate::flow::Action;
use crate::look::keyboard::{cap_of, label};
use crate::look::{ENERGY, GOLD, IVORY, LIFE, MIST, Symbol, strong, symbol, words};

/// Widths of the two halves. The left one has the longer sentences.
const HALVES: [f32; 2] = [610.0, 530.0];

/// A quest that is not finished yet, as it stands on the page.
struct Errand {
    /// Its place among the items. That of the main story is 0, and stays free once the story is told.
    index: usize,
    /// Whom the hero does it for.
    giver: PersonId,
    title: String,
    task: String,
    /// What the compass calls it.
    name: &'static str,
}

/// What somebody of the village has given for a finished quest.
struct Given {
    by: PersonId,
    name: String,
    effect: String,
}

/// The number of the quest that the compass shows. If it shows none, the light falls on the first one of the page.
pub fn followed(facts: &Facts) -> usize {
    facts.running().map_or(0, place_of_the_followed_one)
}

fn place_of_the_followed_one(game: &Progress) -> usize {
    let name = ts_quests::followed(game).map(|open| open.quest.name);
    let place = ts_quests::open(game).position(|open| Some(open.quest.name) == name);
    place.map_or(0, |place| place + 1)
}

fn errands(game: &Progress, settings: &Settings) -> Vec<Errand> {
    let seeds = game.seed_count();
    let task = if seeds < SEEDS {
        "incarico-semi-trova"
    } else {
        "incarico-semi-pianta"
    };
    let story = (!game.is_won).then(|| Errand {
        index: 0,
        giver: PersonId::Mirta,
        title: say("incarico-semi", Some(game), settings, &[]),
        task: say(
            task,
            Some(game),
            settings,
            &[("fatti", seeds.into()), ("tutti", SEEDS.into())],
        ),
        name: ts_quests::SEEDS,
    });
    let others = ts_quests::open(game).enumerate().map(|(place, open)| {
        let progress = [("fatti", open.count.into()), ("tutti", open.of.into())];
        let task = open.quest.tasks.get(open.task).map_or("", |task| task.says);
        Errand {
            index: place + 1,
            giver: open.quest.giver,
            title: say(open.quest.title, Some(game), settings, &[]),
            task: say(task, Some(game), settings, &progress),
            name: open.quest.name,
        }
    });
    story.into_iter().chain(others).collect()
}

fn gifts(game: &Progress, settings: &Settings) -> Vec<Given> {
    let finished = ts_quests::quests().iter().filter(|quest| game.has_finished(quest.name));
    let given = finished.filter_map(|quest| {
        let name = quest.gift?;
        let value = match ts_rules::gift(quest.name)? {
            Gift::Life(share) | Gift::Energy(share) | Gift::Recharge(share) => {
                ("parte", (share * 100.0).round().into())
            }
            Gift::Flasks(more) => ("fiale", more.into()),
        };
        Some(Given {
            by: quest.giver,
            name: say(name, Some(game), settings, &[]),
            effect: say(&format!("{name}-effetto"), Some(game), settings, &[value]),
        })
    });
    given.collect()
}

pub fn character(sheet: &mut Parent, slide: Slide, facts: &Facts, back: Key) {
    shade(sheet, 0.90);
    let Some(game) = facts.running() else { return };
    let settings = &facts.options.0;
    let (errands, gifts) = (errands(game, settings), gifts(game, settings));
    let followed = place_of_the_followed_one(game);
    // Whatever the compass does not show can be chosen, also when it is the only quest: once the story is told, nothing else leads there.
    let is_choice = errands.iter().any(|errand| errand.index != followed);
    sheet.spawn((page(), slide, Pickable::IGNORE)).with_children(|page| {
        heading(page, key!("scheda-titolo"));
        let both = Node {
            align_items: AlignItems::Stretch,
            column_gap: px(20),
            ..default()
        };
        page.spawn((both, Pickable::IGNORE)).with_children(|both| {
            let half = |width: f32| {
                plate(Node {
                    width: px(width),
                    padding: UiRect::axes(px(22), px(12)),
                    ..column(5.0)
                })
            };
            both.spawn(half(HALVES[0])).with_children(|half| {
                hero(half, game, facts.vigour(game));
                abilities(half, game, settings);
            });
            both.spawn(half(HALVES[1])).with_children(|half| {
                half.spawn(caption(key!("scheda-incarichi")));
                if game.is_won {
                    half.spawn((
                        row(12.0),
                        Pickable::IGNORE,
                        children![
                            symbol(Symbol::Done, 28.0, GOLD),
                            words(text(key!("fine-titolo")), 17.0, IVORY)
                        ],
                    ));
                }
                for errand in &errands {
                    entry(half, errand, errand.index == followed, is_choice);
                }
                half.spawn(caption(key!("scheda-doni")));
                for given in &gifts {
                    gift(half, given);
                }
                if gifts.is_empty() {
                    half.spawn(words(text(key!("scheda-senza-doni")), 15.5, MIST));
                }
            });
        });
    });
    hints(sheet, is_choice.then_some(key!("aiuto-scegli")), Some(back));
}

/// Who it is, how strong, and how much of that is left.
fn hero(half: &mut Parent, game: &Progress, [life, energy]: [[f32; 2]; 2]) {
    half.spawn((row(16.0), Pickable::IGNORE)).with_children(|line| {
        line.spawn(symbol(Symbol::Hero(game.hero), 54.0, GOLD));
        let name = Node {
            flex_grow: 1.0,
            ..column(0.0)
        };
        line.spawn((
            name,
            Pickable::IGNORE,
            children![
                strong(text(names::hero(game.hero)), 26.0, IVORY),
                words(text(names::hero_role(game.hero)), 16.0, MIST),
            ],
        ));
        let level = fill(key!("partita-livello"), &[("livello", game.level.into())]);
        line.spawn(strong(level, 24.0, GOLD));
    });
    // After the last level there is nothing more to gain.
    let experience = ts_rules::next_level(game.level).map(|needed| [game.experience as f32, needed as f32]);
    let bars = [
        (key!("scheda-esperienza"), GOLD, experience),
        (key!("eroi-vita"), LIFE, Some(life)),
        (key!("eroi-energia"), ENERGY, Some(energy)),
    ];
    for (title, color, amount) in bars {
        let Some([now, full]) = amount else { continue };
        // Whoever is alive has something left.
        let [now, full] = [now.ceil(), full.ceil()];
        let value = fill(key!("scheda-misura"), &[("ora", now.into()), ("tutta", full.into())]);
        bar(half, title, color, now / full.max(1.0), value, [84.0, 92.0]);
    }
}

/// What he heals and fights with, and the keys for it.
fn abilities(half: &mut Parent, game: &Progress, settings: &Settings) {
    let room = ts_rules::boon(game).flasks;
    half.spawn((row(12.0), Pickable::IGNORE)).with_children(|line| {
        line.spawn((row(1.0), Pickable::IGNORE)).with_children(|flasks| {
            for index in 0..room {
                let color = if index < game.sap { GOLD } else { IVORY.with_alpha(0.22) };
                flasks.spawn(symbol(Symbol::Flask, 24.0, color));
            }
        });
        let count = fill(
            key!("scheda-linfa"),
            &[("piene", game.sap.into()), ("tutte", room.into())],
        );
        line.spawn(words(count, 16.0, IVORY));
        line.spawn(cap_of(settings, Control::Cura, 11.0));
    });
    half.spawn(caption(key!("eroi-armi")));
    for (weapon, control) in game
        .hero
        .weapons()
        .into_iter()
        .zip([Control::ArmaUno, Control::ArmaDue])
    {
        let about = text(names::weapon_use(weapon));
        let key = Some(label(settings, control));
        skill(half, Symbol::Weapon(weapon), names::weapon(weapon), key, about);
    }
    half.spawn(caption(key!("eroi-superpoteri")));
    for (power, control) in game
        .hero
        .powers()
        .into_iter()
        .zip([Control::PotereUno, Control::PotereDue])
    {
        let key = Some(label(settings, control));
        skill(half, Symbol::Power(power), names::power(power), key, effect(power));
    }
}

/// Whoever chooses a quest is led there by the compass. If it does so already, he only wants to get on. Without a choice the quest is only
/// read, and Enter leads back as well.
fn entry(half: &mut Parent, errand: &Errand, is_followed: bool, is_choice: bool) {
    let action = if is_followed {
        Action::Back
    } else {
        Action::Follow(errand.name)
    };
    let node = Node {
        padding: UiRect::new(px(10), px(10), px(5), px(6)),
        // The golden edge stands outside, and the symbols below each other.
        margin: UiRect::horizontal(px(-14)),
        column_gap: px(12),
        // As in a choice. Nothing moves when there is none any more.
        border: UiRect::left(px(4)),
        align_items: AlignItems::Center,
        ..default()
    };
    let mut line = if is_choice {
        half.spawn(choice(errand.index, action, node))
    } else {
        half.spawn((node, Pickable::IGNORE))
    };
    line.with_children(|line| {
        line.spawn(symbol(sign(errand.giver), 34.0, GOLD));
        let about = Node {
            flex_grow: 1.0,
            flex_shrink: 1.0,
            flex_basis: px(0),
            ..column(0.0)
        };
        line.spawn((about, Pickable::IGNORE)).with_children(|about| {
            let head = Node {
                justify_content: JustifyContent::SpaceBetween,
                ..row(12.0)
            };
            about.spawn((head, Pickable::IGNORE)).with_children(|head| {
                if is_choice {
                    head.spawn(label_of(errand.index, &errand.title, 19.0));
                } else {
                    head.spawn(strong(&errand.title, 19.0, IVORY));
                }
                if is_followed {
                    head.spawn((
                        row(4.0),
                        Pickable::IGNORE,
                        children![
                            symbol(Symbol::Marker, 18.0, GOLD),
                            words(text(key!("scheda-seguito")), 14.0, GOLD),
                        ],
                    ));
                }
            });
            about.spawn(words(&errand.task, 15.5, MIST));
        });
    });
}

fn gift(half: &mut Parent, given: &Given) {
    let about = Node {
        flex_shrink: 1.0,
        ..column(0.0)
    };
    half.spawn((
        row(12.0),
        Pickable::IGNORE,
        children![
            symbol(sign(given.by), 34.0, GOLD),
            (
                about,
                Pickable::IGNORE,
                children![strong(&given.name, 17.0, IVORY), words(&given.effect, 15.5, MIST)],
            ),
        ],
    ));
}

/// In the tests this module answers for `ts_quests`, with two quests of its own. It stands at the end because the check of the texts in
/// `ts_i18n` reads a file only as far as its first test.
#[cfg(test)]
use crate::tests::village as ts_quests;
