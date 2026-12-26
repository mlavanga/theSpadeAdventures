//! Carries out what the director decides: ambushes while the hero roams, and guards around the ancient seeds.

use bevy::prelude::*;
use ts_ai::{Comes, Director, Field, Hiding, Moment, Species, beside, encounters, is_at_altar, species};
use ts_collision::{Nearby, STEP_SECONDS};
use ts_contracts::{
    AppState, Banner, Body, BossFight, Game, Hero, Landmark, MainCamera, PlaySound, Realm, Respawn, SimSet, Sound,
};
use ts_core::{EnemyKind, Family, Progress, Rng};
use ts_quests::What;
use ts_rules::trial;

use crate::boss::Throne;
use crate::foes::{Arena, Foe, Role, appear};
use crate::kinds::Ready;

/// Enemies that know of the hero within this distance count as a fight, in metres.
const FIGHT: f32 = 40.0;
/// Steps between two looks for a hiding place, and steps after which a worse one will do: for an ambush one without a way to the
/// hero, as some can fly or throw, and for guards one that the player sees.
pub const LOOKS: u32 = 6;
const CONTENT: u32 = 180;

/// Who is out there, and why.
#[derive(Resource)]
struct Wild {
    director: Director,
    rng: Rng,
    /// One entry per guard duty in the data.
    posts: Vec<Post>,
    /// An ambush that is looking for a hiding place, and for how many steps.
    waits: Option<(Vec<EnemyKind>, u32)>,
    /// The kinds that have attacked the hero in this game.
    met: Vec<EnemyKind>,
}

/// The guards of one seed.
#[derive(Clone, Copy, Default)]
struct Post {
    /// How many belong to it. Drawn once per game.
    strength: Option<u32>,
    /// How many are there, and how many have fallen.
    here: u32,
    fallen: u32,
    /// For how many steps it has been looking for a place for the next one.
    steps: u32,
}

impl Wild {
    fn new(seed: u64) -> Self {
        Self {
            director: Director::new(seed),
            rng: Rng::new(seed, "guards"),
            posts: vec![Post::default(); encounters().guards.len()],
            waits: None,
            met: Vec::new(),
        }
    }

    /// Everything begins anew, but whom the hero has met he still knows: only the others come more often than usual.
    fn again(&mut self, seed: u64) {
        let mut met = std::mem::take(&mut self.met);
        *self = Self::new(seed);
        self.director.reach(&mut met, 0.0);
        self.met = met;
    }
}

impl FromWorld for Wild {
    fn from_world(_: &mut World) -> Self {
        Self::new(0)
    }
}

pub fn build(app: &mut App) {
    app.init_resource::<Wild>()
        .add_systems(OnEnter(AppState::InGame), begin)
        .add_systems(FixedUpdate, (watch, guard, ambush).chain().in_set(SimSet::Outcome))
        .add_systems(PostUpdate, begin_again.run_if(on_message::<Respawn>));
}

/// The time played makes every beginning different.
fn seed(game: Option<Res<Game>>) -> u64 {
    game.map_or(0, |game| game.0.seed ^ u64::from(game.0.seconds_played.to_bits()))
}

/// A new game or a continued one.
fn begin(mut wild: ResMut<Wild>, game: Option<Res<Game>>) {
    *wild = Wild::new(seed(game));
}

/// The hero goes on from an altar.
fn begin_again(mut wild: ResMut<Wild>, game: Option<Res<Game>>) {
    wild.again(seed(game));
}

/// Counts the fallen guards, and lets those go whom the hero has left far behind.
fn watch(
    mut commands: Commands,
    mut wild: ResMut<Wild>,
    realm: Res<Realm>,
    heroes: Query<&Body, (With<Hero>, Without<Foe>)>,
    mut foes: Query<(Entity, &mut Foe, &Body)>,
) {
    let Ok(hero) = heroes.single() else {
        return;
    };
    let data = encounters();
    for (entity, mut foe, body) in &mut foes {
        let far = body.mover.feet.distance(hero.mover.feet);
        if let Role::Reigns(_) = foe.role {
            // `boss` looks after him.
            continue;
        }
        if let Role::Guards(post) = foe.role {
            let seed = realm.places.seeds[data.guards[post].seed];
            let post = &mut wild.posts[post];
            if foe.is_down() {
                post.here = post.here.saturating_sub(1);
                post.fallen += 1;
                foe.role = Role::Hunts;
            } else if seed.distance(hero.mover.feet) > data.leave && far > data.arrive {
                post.here = post.here.saturating_sub(1);
                commands.entity(entity).despawn();
            }
        } else if !foe.is_down() {
            foe.lost = if far > data.lost.0 {
                foe.lost + STEP_SECONDS
            } else {
                0.0
            };
            if foe.lost > data.lost.1 {
                commands.entity(entity).despawn();
            }
        }
    }
}

/// What the player sees.
pub fn hiding(hero: &Body, camera: Option<&Transform>) -> Hiding {
    Hiding {
        hero: hero.mover.feet,
        eye: camera.map_or(hero.mover.head() - hero.forward() * 5.0, |camera| camera.translation),
        view: camera.map_or(hero.forward(), |camera| *camera.forward()),
    }
}

/// Posts the guards of a seed one after the other when the hero comes near it for the first time or again.
fn guard(
    mut commands: Commands,
    mut arena: ResMut<Arena>,
    mut wild: ResMut<Wild>,
    ready: Res<Ready>,
    realm: Res<Realm>,
    game: Res<Game>,
    heroes: Query<&Body, (With<Hero>, Without<Foe>)>,
    foes: Query<&Foe>,
    cameras: Query<&Transform, With<MainCamera>>,
    fight: Res<BossFight>,
) {
    let Ok(hero) = heroes.single() else {
        return;
    };
    if fight.0.is_some() {
        return;
    }
    let data = encounters();
    let mut room = data
        .most
        .saturating_sub(foes.iter().filter(|foe| !foe.is_down()).count());
    let hiding = hiding(hero, cameras.iter().next());
    let Wild { posts, rng, .. } = &mut *wild;
    for (index, (duty, post)) in data.guards.iter().zip(posts).enumerate() {
        let seed = realm.places.seeds[duty.seed];
        let apart = hero.mover.feet.distance(seed);
        if apart > data.arrive || game.0.has_seed(duty.seed as u8) || !ready.0.contains(&duty.kind) {
            post.steps = 0;
            continue;
        }
        let strength = *post.strength.get_or_insert_with(|| duty.draw(game.0.difficulty, rng));
        if room == 0 || post.here + post.fallen >= strength {
            continue;
        }
        post.steps += 1;
        if post.steps % LOOKS != 1 {
            continue;
        }
        let kind = duty.who_at(post.here + post.fallen, (game.0.difficulty, game.0.level), &ready.0);
        let body = species(kind);
        let size = (body.radius, body.height);
        let Arena { field, nearby, .. } = &mut *arena;
        let mut find = |will_do: bool| {
            beside(&realm.solids, field, rng, seed, duty.ring, body.radius, |place| {
                !is_at_altar(place, &realm.places.altars)
                    && (will_do || !hiding.sees(&realm.solids, nearby, place + rise(kind), size))
            })
        };
        // Guards that somebody sees coming are better than none.
        let mut place = find(false);
        if place.is_none() && (apart > data.unnoticed || post.steps > CONTENT) {
            place = find(true);
        }
        let Some(place) = place else {
            continue;
        };
        appear(
            &mut commands,
            &mut arena,
            (kind, game.0.seed),
            (trial(game.0.difficulty), game.0.level),
            place + rise(kind),
            rng.heading(),
            Role::Guards(index),
        );
        post.here += 1;
        room -= 1;
    }
}

/// How high above the ground a kind appears: just above it, or in the air.
pub fn rise(kind: EnemyKind) -> Vec3 {
    Vec3::Y * if species(kind).flies() { 1.4 } else { 0.05 }
}

/// The family that the quest on the compass asks for.
fn wanted(progress: &Progress) -> Option<Family> {
    match ts_quests::followed(progress)?.what() {
        What::Defeat(family, _) => Some(family),
        _ => None,
    }
}

/// Where each family lives, in the order of [`Family::ALL`].
fn homes(landmarks: &[Landmark]) -> [Option<(Vec3, f32)>; 3] {
    let names = &encounters().homes;
    std::array::from_fn(|family| {
        let name = names.get(&Family::ALL[family])?;
        let home = landmarks.iter().find(|landmark| landmark.name == name)?;
        Some((home.center, home.radius))
    })
}

/// Where somebody breaks out of the ground: so far from the hero as its kind wants it, and before the eyes of the player if that is possible.
/// Whoever cannot walk has to see the hero from there.
pub fn below(
    realm: &Realm,
    (field, nearby): (&mut Field, &mut Nearby),
    rng: &mut Rng,
    hiding: &Hiding,
    (body, ring): (&Species, (f32, f32)),
) -> Option<Vec3> {
    let chest = hiding.hero + Vec3::Y;
    [true, false].into_iter().find_map(|is_shown| {
        beside(&realm.solids, field, rng, hiding.hero, ring, body.radius, |place| {
            let eyes = place + Vec3::Y * body.eyes;
            !is_at_altar(place, &realm.places.altars)
                && (!is_shown || hiding.sees(&realm.solids, nearby, place, (body.radius, body.height)))
                && (!body.is_rooted() || realm.solids.cast(nearby, eyes, chest - eyes, 0.05).is_none())
        })
    })
}

/// Lets an ambush come out of hiding, or out of the ground, when the director says so.
fn ambush(
    mut commands: Commands,
    mut arena: ResMut<Arena>,
    mut wild: ResMut<Wild>,
    ready: Res<Ready>,
    realm: Res<Realm>,
    game: Res<Game>,
    throne: Res<Throne>,
    heroes: Query<&Body, (With<Hero>, Without<Foe>)>,
    foes: Query<(&Foe, &Body)>,
    cameras: Query<&Transform, With<MainCamera>>,
    mut banners: MessageWriter<Banner>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let Ok(hero) = heroes.single() else {
        return;
    };
    if game.0.is_won {
        // The heart of the forest burns again: the machines are silent, the mud retreats and the spiders go home.
        wild.waits = None;
        return;
    }
    let feet = hero.mover.feet;
    let homes = homes(&realm.places.landmarks);
    if throne.is_quiet(feet, &homes) {
        // Time stands still for the director as long as a lord reigns here, and for a while after his fall.
        wild.waits = None;
        return;
    }
    let alive = || foes.iter().filter(|(foe, _)| !foe.is_down());
    let fights = |(foe, body): &(&Foe, &Body)| foe.brain.is_alert() && body.mover.feet.distance(feet) < FIGHT;
    let trial = trial(game.0.difficulty);
    let moment = Moment {
        trial,
        hero: feet,
        level: game.0.level,
        altars: &realm.places.altars,
        homes,
        ready: &ready.0,
        wanted: wanted(&game.0),
        enemies: alive().count(),
        is_fighting: alive().any(|foe| fights(&foe)),
    };
    let wild = &mut *wild;
    let mut landmarks = realm.places.landmarks.iter();
    let refuge = landmarks.find(|landmark| landmark.name == encounters().refuge);
    wild.director
        .spare(refuge.map(|landmark| (landmark.center, landmark.radius)));
    if let Some(group) = wild.director.step(STEP_SECONDS, &moment) {
        wild.waits = Some((group, 0));
    }
    let Some((mut group, steps)) = wild.waits.take() else {
        return;
    };
    if wild.director.is_quiet(&moment) || moment.is_fighting {
        // The hero has come to an altar in the meantime, or somebody else has found him.
        return;
    }
    if !steps.is_multiple_of(LOOKS) {
        wild.waits = Some((group, steps + 1));
        return;
    }
    // Guards may have come in the meantime.
    group.truncate(encounters().most.saturating_sub(moment.enemies));
    let height = feet.y - realm.solids.ground(feet.x, feet.z);
    wild.director.reach(&mut group, height);
    group.retain(|kind| ready.0.contains(kind));
    if group.is_empty() {
        return;
    }
    let hiding = hiding(hero, cameras.iter().next());
    let runs = |kind: &&EnemyKind| species(**kind).comes == Comes::Runs;
    let widest = group
        .iter()
        .filter(runs)
        .map(|kind| species(*kind))
        .max_by(|a, b| a.radius.total_cmp(&b.radius));
    // Whoever comes out of the ground needs no hiding place.
    let mut center = None;
    if let Some(widest) = widest {
        let size = (widest.radius, widest.height);
        let Arena { field, nearby, .. } = &mut *arena;
        let place = hiding.place(&realm.solids, field, nearby, wild.director.rng(), size);
        center = place
            .filter(|(_, can_walk)| *can_walk || steps >= CONTENT)
            .map(|(place, _)| place);
        if center.is_none() {
            // Nowhere to hide around here. A little later the hero is somewhere else.
            wild.waits = Some((group, steps + 1));
            return;
        }
    }
    let rng = wild.director.rng();
    let mut heard = center;
    for kind in group {
        let body = species(kind);
        let size = (body.radius, body.height);
        let Arena { field, nearby, .. } = &mut *arena;
        let place = match (body.comes, center) {
            (Comes::Rises { ring, .. }, _) => below(&realm, (field, nearby), rng, &hiding, (body, ring)),
            (Comes::Runs, Some(center)) => {
                let place = beside(&realm.solids, field, rng, center, (0.0, 3.5), body.radius, |place| {
                    !hiding.sees(&realm.solids, nearby, place + rise(kind), size)
                });
                // Without a second hidden place they come from the same one: there they part at once.
                Some(place.unwrap_or(center))
            }
            (Comes::Runs, None) => None,
        };
        let Some(place) = place else {
            continue;
        };
        heard = heard.or(Some(place));
        let from = place + rise(kind);
        let foe = appear(
            &mut commands,
            &mut arena,
            (kind, game.0.seed),
            (trial, game.0.level),
            from,
            feet - from,
            Role::Hunts,
        );
        debug!("ambush: {foe} at {from}, the hero is at {feet}");
        if !wild.met.contains(&kind) {
            wild.met.push(kind);
        }
    }
    if heard.is_none() {
        // There is no room for them on this ground.
        return;
    }
    banners.write(Banner {
        text: "avviso-imboscata",
    });
    sounds.write(PlaySound {
        sound: Sound::Ambush,
        at: heard,
    });
}

/// For tests: the quiet beginning is over, and this ambush looks for a hiding place.
#[cfg(test)]
pub fn call(world: &mut World, group: Vec<EnemyKind>) {
    let mut wild = world.resource_mut::<Wild>();
    let nothing = Moment {
        trial: trial(ts_core::Difficulty::Medio),
        hero: Vec3::ZERO,
        level: 1,
        altars: &[],
        homes: [None; 3],
        ready: &[],
        wanted: None,
        enemies: 0,
        is_fighting: false,
    };
    wild.director.step(encounters().first_quiet, &nothing);
    wild.waits = Some((group, 0));
}

#[cfg(test)]
mod tests {
    use ts_core::{Difficulty, Errand, HeroId};

    use super::*;

    /// Of a thousand ambushes for a hero of level 3, the share that begins with this kind.
    fn share(wild: &mut Wild, kind: EnemyKind) -> f32 {
        const TIMES: usize = 1_000;
        let moment = Moment {
            trial: trial(ts_core::Difficulty::Facile),
            hero: Vec3::ZERO,
            level: 3,
            altars: &[],
            homes: [None; 3],
            ready: &[EnemyKind::RagnoTessitore, EnemyKind::GiaguaroDOmbra],
            wanted: None,
            enemies: 0,
            is_fighting: false,
        };
        let mut come = || (0..100).find_map(|_| wild.director.step(20.0, &moment));
        let ambushes = (0..TIMES).filter_map(|_| come());
        ambushes.filter(|group| group.first() == Some(&kind)).count() as f32 / TIMES as f32
    }

    #[test]
    fn a_quest_asks_for_a_family_while_the_compass_shows_it() {
        let mut game = Progress::new(HeroId::Toro, Difficulty::Medio, 1);
        let name = || String::from("ferri");
        game.errands.push(Errand {
            name: name(),
            step: 0,
            count: 0,
        });
        assert_eq!(wanted(&game), None, "the compass shows the seeds");
        game.follows = Some(name());
        assert_eq!(wanted(&game), Some(Family::Robot));
        game.errands[0].step = 1;
        assert_eq!(wanted(&game), None, "enough of them are beaten");
    }

    #[test]
    fn whom_the_hero_has_met_he_still_knows_after_a_fall() {
        let jaguar = EnemyKind::GiaguaroDOmbra;
        let mut wild = Wild::new(1);
        // Weights of 3 and 1.5, and three times as much for somebody new.
        assert!((share(&mut wild, jaguar) - 0.6).abs() < 0.06);
        wild.met.push(jaguar);
        wild.posts[0].fallen = 2;
        for seed in [2, 3] {
            wild.again(seed);
            assert!(wild.posts[0].fallen == 0 && wild.met == [jaguar]);
            assert!((share(&mut wild, jaguar) - 1.0 / 3.0).abs() < 0.06, "he is new again");
        }
    }
}
