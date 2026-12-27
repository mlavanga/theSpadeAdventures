//! The people of the village: where they stand, and how the hero talks to them.
//!
//! Who they are, what they say and what they ask for is in `crates/quests`. The next one of them needs nothing here.

#[cfg(test)]
mod tests;

use bevy::prelude::*;
use ts_collision::{Solids, graze};
use ts_contracts::{
    Answer, AppState, Body, Does, Follow, Game, Hero, Intent, MainAction, Person, Phase, PlaySound, Realm, ShowSet,
    Sound, Speech, Talk, Vines,
};
use ts_core::PersonId;
use ts_quests::{Conversation, Villager};

use crate::lords::Rumours;
use crate::tale::TALE;
use crate::{Course, Reward};

/// Between two places that are looked at, and how many lie on a circle around the usual one.
const STEP: f32 = 0.5;
const AROUND: u32 = 16;
/// Height of a mouth.
const MOUTH: f32 = 1.5;

/// What is being said. Empty unless the phase is `Talking` or about to be.
#[derive(Resource, Default)]
pub struct Dialogue(Option<Conversation>);

pub fn build(app: &mut App) {
    app.init_resource::<Dialogue>()
        .add_systems(OnExit(Phase::Talking), fall_silent)
        // Something else can happen in the step in which a conversation begins.
        .add_systems(OnEnter(Phase::Fallen), fall_silent)
        .add_systems(OnEnter(Phase::Paused), fall_silent)
        .add_systems(
            Update,
            (
                (go_on, follow)
                    .after(ShowSet::Interface)
                    .run_if(in_state(AppState::InGame))
                    .run_if(resource_exists::<Game>),
                behave.before(ShowSet::Animation).run_if(in_state(AppState::InGame)),
            ),
        );
}

/// Everybody goes to his place.
pub fn gather(mut commands: Commands, game: Option<Res<Game>>, realm: Option<Res<Realm>>, vines: Option<Res<Vines>>) {
    let (Some(game), Some(realm), Some(vines)) = (game, realm, vines) else {
        return;
    };
    let mut taken: Vec<Vec3> = Vec::new();
    let is_here = |person: &&Villager| ts_quests::is_here(&game.0, person.id);
    for villager in ts_quests::people().iter().filter(is_here) {
        let place = place(villager, &realm, &vines, &taken);
        taken.push(place);
        let start = realm.places.start.with_y(place.y);
        commands.spawn((
            Person {
                id: villager.id,
                does: Does::Stands,
            },
            Transform::from_translation(place).looking_at(start, Vec3::Y),
            DespawnOnExit(AppState::InGame),
        ));
    }
}

/// Where somebody stands: at his usual place, or at the nearest one where he is in nobody's way.
fn place(villager: &Villager, realm: &Realm, vines: &Vines, taken: &[Vec3]) -> Vec3 {
    let places = &realm.places;
    let on_ground = |place: Vec3| place.with_y(realm.solids.ground(place.x, place.z));
    let ahead = |turn: f32| Quat::from_rotation_y(places.start_yaw - turn) * Vec3::NEG_Z;
    let usual = places.start + ahead(villager.turn.to_radians()) * villager.away;
    let circles = (TALE.village.search / STEP) as u32;
    let around = (1..=circles).flat_map(|circle| (0..AROUND).map(move |side| (circle, side)));
    let around = around.map(|(circle, side)| {
        let turn = side as f32 * std::f32::consts::TAU / AROUND as f32;
        usual + ahead(turn) * (circle as f32 * STEP)
    });
    let mut best = (f32::MAX, on_ground(usual));
    for spot in std::iter::once(usual).chain(around).map(on_ground) {
        let lacks = lacks(spot, realm, vines, taken);
        if lacks < best.0 {
            best = (lacks, spot);
        }
        // The nearest one comes first.
        if lacks <= 0.0 {
            break;
        }
    }
    best.1
}

/// By how many metres somebody here is too near to things that need their room. 0: he is in nobody's way.
///
/// Beside a seed, the heart of the forest, or a vine Enter means that, and nobody could talk to him.
fn lacks(spot: Vec3, realm: &Realm, vines: &Vines, taken: &[Vec3]) -> f32 {
    let (village, places, tuning) = (&TALE.village, &realm.places, ts_traversal::tuning());
    let near = &tuning.near;
    let missing = |place: Vec3, room: f32| (room - spot.distance(place)).max(0.0);
    let hands = spot.y + tuning.swing.hands;
    // A leap leads this much higher.
    let highest = hands + tuning.leap.rise * tuning.leap.rise / (2.0 * tuning.gravity);
    // At rest: somebody may just have let go of one.
    let ropes = vines.0.iter().map(|vine| (vine, vine.anchor - Vec3::Y * vine.length));
    let ropes = ropes.filter(|(vine, tip)| vine.is_ladder || tip.y < highest);
    let ropes = ropes.map(|(vine, tip)| {
        let reach = if vine.is_ladder {
            tuning.climb.reach
        } else {
            tuning.leap.reach
        };
        missing(tip.with_y(spot.y), near.talk + reach)
    });
    let seeds = places.seeds.iter().map(|seed| missing(*seed, near.talk + near.seed));
    let others = places.altars.iter().chain(taken).chain([&places.start]);
    ropes
        .chain(seeds)
        .chain(others.map(|other| missing(*other, village.apart)))
        .chain([missing(places.heart, near.talk + near.heart)])
        .chain([rises(spot, &realm.solids), crowds(spot, &realm.solids)])
        .sum()
}

/// By how much the ground is steeper than somebody likes it.
fn rises(spot: Vec3, solids: &Solids) -> f32 {
    let steps = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].map(|way| {
        let beside = spot + way;
        (solids.ground(beside.x, beside.z) - spot.y).abs()
    });
    (steps.into_iter().fold(0.0, f32::max) - TALE.village.level).max(0.0)
}

/// How many trunks, roots, stones and platforms are too near.
fn crowds(spot: Vec3, solids: &Solids) -> f32 {
    /// Over what is lower the hero steps, and under what is higher he walks.
    const BODY: [f32; 2] = [0.4, 1.9];
    /// Nobody stands with his feet in a root either.
    const FEET: ([f32; 2], f32) = ([0.0, 0.4], 0.5);
    let near = |([low, high], room): ([f32; 2], f32)| {
        let core = [spot + Vec3::Y * low, spot + Vec3::Y * high];
        let beside = Vec3::new(room, 0.0, room);
        let trunks = solids.capsules_in(core[0] - beside, core[1] + beside).filter(|trunk| {
            let way = trunk.segment.b - trunk.segment.a;
            graze(core, room + trunk.radius, trunk.segment.a, way).is_some()
        });
        trunks.count()
    };
    let free = TALE.village.free;
    let floors = solids.floors().iter().filter(|floor| {
        let is_beside = (spot.y - 0.5..spot.y + BODY[1] + 0.5).contains(&floor.center.y);
        is_beside && floor.center.xz().distance(spot.xz()) < floor.radius + free
    });
    (near((BODY, free)) + near(FEET) + floors.count()) as f32
}

/// The hero asks somebody to talk. The world waits from the next frame on, and the page is there already.
pub fn greet(
    intent: Res<Intent>,
    action: Res<MainAction>,
    game: Res<Game>,
    course: Res<Course>,
    mut next: ResMut<NextState<Phase>>,
    mut dialogue: ResMut<Dialogue>,
    mut talk: ResMut<Talk>,
    people: Query<(&Person, &Transform)>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let (true, MainAction::Talk(who), NextState::Unchanged) = (intent.main, *action, &*next) else {
        return;
    };
    // Nobody misses how the heart of the forest catches fire.
    if course.ending.is_some() {
        return;
    }
    if let Some(place) = place_of(who, &people) {
        let conversation = Conversation::begin(&game.0, who);
        say(&conversation, place, &mut talk, &mut sounds);
        dialogue.0 = Some(conversation);
        next.set(Phase::Talking);
    }
}

fn place_of(who: PersonId, people: &Query<(&Person, &Transform)>) -> Option<Vec3> {
    let person = people.iter().find(|(person, _)| person.id == who);
    person.map(|(_, place)| place.translation)
}

/// Shows a page.
fn say(conversation: &Conversation, place: Vec3, talk: &mut Talk, sounds: &mut MessageWriter<PlaySound>) {
    let who = conversation.who();
    talk.0 = Some(Speech {
        who,
        text: conversation.text(),
        answers: conversation.answers(),
    });
    sounds.write(PlaySound {
        sound: Sound::Speech(who),
        at: Some(place + Vec3::Y * MOUTH),
    });
    let mut heard = TALE.village.heard.iter();
    if let Some((_, heard, above)) = heard.find(|(page, ..)| page.name() == conversation.text()) {
        sounds.write(PlaySound {
            sound: heard.sound(),
            at: Some(place + Vec3::Y * *above),
        });
    }
}

/// The bell greets whoever comes home, once it hangs there again.
pub fn ring(
    realm: Option<Res<Realm>>,
    heroes: Query<&Body, With<Hero>>,
    game: Option<Res<Game>>,
    mut course: ResMut<Course>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let (Some(realm), Some(hero), Some(game)) = (realm, heroes.iter().next(), game) else {
        return;
    };
    let (bell, home) = (&TALE.village.bell, realm.places.start);
    let far = hero.mover.feet.with_y(home.y).distance(home);
    if !course.is_away && far > bell.far {
        course.is_away = true;
    } else if course.is_away && far < bell.near {
        course.is_away = false;
        if ts_quests::is_settled(&game.0, &bell.after) {
            sounds.write(PlaySound {
                sound: Sound::Bell,
                at: Some(home + Vec3::Y * bell.high),
            });
        }
    }
}

/// The player has answered: the next page, or the end. The last page stays until the phase has changed.
fn go_on(
    mut answers: MessageReader<Answer>,
    mut next: ResMut<NextState<Phase>>,
    mut dialogue: ResMut<Dialogue>,
    mut talk: ResMut<Talk>,
    mut course: ResMut<Course>,
    people: Query<(&Person, &Transform)>,
    mut reward: Reward,
) {
    // Nobody has read what a second answer in the same frame would mean.
    let answer = answers.read().next().copied();
    answers.clear();
    let (Some(answer), Some(conversation)) = (answer, &mut dialogue.0) else {
        return;
    };
    let (who, page) = (conversation.who(), conversation.text());
    let Some(news) = conversation.answer(&mut reward.game.0, answer.0) else {
        // Without such an answer it stays the same page.
        if conversation.text() != page {
            let place = place_of(who, &people).unwrap_or(reward.place());
            say(conversation, place, &mut talk, &mut reward.sounds);
        }
        return;
    };
    dialogue.0 = None;
    next.set(Phase::Running);
    reward.bring(&news);
    if who == PersonId::Mirta && !reward.game.0.is_won && answer != Answer::SKIP {
        // She has told the beginning of the story herself. Whoever did not listen hears it from the forest.
        course.said = course.lines.len();
    }
}

fn fall_silent(mut dialogue: ResMut<Dialogue>, mut talk: ResMut<Talk>) {
    dialogue.0 = None;
    talk.set_if_neq(Talk(None));
}

/// The player has chosen what the compass shows. The game may be paused.
fn follow(mut chosen: MessageReader<Follow>, mut game: ResMut<Game>) {
    for quest in chosen.read() {
        ts_quests::follow(&mut game.0, quest.0);
    }
}

fn behave(dialogue: Res<Dialogue>, game: Option<Res<Game>>, rumours: Res<Rumours>, mut people: Query<&mut Person>) {
    let partner = dialogue.0.as_ref().map(Conversation::who);
    let is_feast = rumours.is_feast || game.is_some_and(|game| game.0.is_won);
    for mut person in &mut people {
        let id = person.id;
        let does = match is_feast {
            _ if partner == Some(id) => Does::Talks,
            true => Does::Dances,
            false => Does::Stands,
        };
        person.set_if_neq(Person { id, does });
    }
}
