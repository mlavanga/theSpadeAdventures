//! The lords of the zones. Each of them waits in the middle of his arena, wakes up when the hero comes in or strikes him, calls for help, heals
//! when he is left alone, and falls once in a game. How he fights is in `ts_ai`: here is when it begins, who helps him, and what comes after it.
//!
//! An arena is a landmark of the forest. Where it is missing nothing happens, and the same holds for a lord who has no body yet.

use bevy::prelude::*;
use ts_ai::{Comes, Form, Harm as Nature, LANDS, Mood, beside, encounters, is_at_altar, species};
use ts_collision::STEP_SECONDS;
use ts_contracts::{
    Act, AppState, Banner, Body, BossFight, Burst, Conditions, Effect, Game, Harm, Hero, Keep, Life, MainCamera,
    PlaySound, Realm, Respawn, Shake, SimSet, Sound, Strike,
};
use ts_core::{EnemyKind, Family, Rng};
use ts_rules::trial;

use crate::ambush::{LOOKS, below, hiding, rise};
use crate::foes::{ARMOUR, Arena, Foe, Role, appear, fall, suffer};
use crate::kinds::Ready;

/// He is there as soon as the hero is so near to the rim of his arena, and gone when the hero is so much farther away, in metres.
const COMES: f32 = 60.0;
const GOES: f32 = 20.0;
/// Whoever goes on with a game inside the arena wakes him up with his first steps: after so many metres.
const STIRS: f32 = 1.5;
/// The hero has got away when the lord has turned back for so long, in seconds. From then on he heals this share of his life every second.
const CALMS: f32 = 0.8;
const HEALS: f32 = 0.10;
/// His roar throws back whoever is so near, in metres, and gives him this velocity away from the lord and upwards.
const ROARS: f32 = 6.0;
const THROWS: (f32, f32) = (9.0, 3.5);
/// At most so many help him at the same time. They come in at the rim of the arena, so many metres before or behind it.
const HELPERS: usize = 3;
const RIM: (f32, f32) = (-3.0, 5.0);
/// For so many steps they look for a place which the player does not see.
const SHY: u32 = 30;
/// No ambush comes nearer to the rim of an arena than this, in metres. After the fall of the lord there is peace around the arena and at the home
/// of his family for so many times as long as usual between two ambushes.
const SPARES: f32 = 15.0;
const RESTS: f32 = 2.0;
/// The radius of an arena that somebody has made in the middle of the forest to try a lord out.
const MAKESHIFT: f32 = 18.0;

/// Which landmark belongs to a lord, and what is said when he wakes up and when he has fallen.
struct Court {
    lord: EnemyKind,
    arena: &'static str,
    wakes: &'static str,
    falls: &'static str,
}

const COURTS: [Court; 3] = [
    Court {
        lord: EnemyKind::Mapinguari,
        arena: "luogo-radura",
        wakes: "capo-mapinguari-inizio",
        falls: "capo-mapinguari-fine",
    },
    Court {
        lord: EnemyKind::ColossoDisboscatore,
        arena: "luogo-piazzale",
        wakes: "capo-colosso_disboscatore-inizio",
        falls: "capo-colosso_disboscatore-fine",
    },
    Court {
        lord: EnemyKind::ReDellaFangaia,
        arena: "luogo-trono",
        wakes: "capo-re_della_fangaia-inizio",
        falls: "capo-re_della_fangaia-fine",
    },
];

/// The lord to whose arena the hero has come. The arenas are far apart: there is never more than one.
#[derive(Resource)]
pub struct Throne {
    lord: Option<Lord>,
    /// A zone whose lord has just fallen, the arena in it, and for how many more seconds nobody lies in wait there.
    rest: Option<(Family, (Vec3, f32), f32)>,
    rng: Rng,
}

struct Lord {
    court: &'static Court,
    own: Entity,
    /// Middle and radius of his arena.
    middle: Vec3,
    radius: f32,
    /// Where the hero stood when the lord came, if that was in the arena: he may look around first.
    guest: Option<Vec3>,
    /// For how long he has let the hero go.
    calm: f32,
    /// Whom he has called and who is not there yet, and for how many steps the next one has been looking for a place.
    calls: Vec<EnemyKind>,
    steps: u32,
    /// How much of his strike was over in the step before, and how many steps he has been breathing.
    struck: f32,
    breaths: u32,
}

impl FromWorld for Throne {
    fn from_world(_: &mut World) -> Self {
        Self::new(0)
    }
}

impl Throne {
    fn new(seed: u64) -> Self {
        Self {
            lord: None,
            rest: None,
            rng: Rng::new(seed, "lords"),
        }
    }

    /// Whether nobody attacks from an ambush here and now: around an arena whose lord is there, and for a while after his fall also at the home
    /// of his family. `homes` are those of all families, in their order.
    pub fn is_quiet(&self, feet: Vec3, homes: &[Option<(Vec3, f32)>; 3]) -> bool {
        let is_within = |middle: Vec3, radius: f32| flat(feet - middle).length() < radius;
        let reigns = |lord: &Lord| is_within(lord.middle, lord.radius + SPARES);
        let rests = |(family, (middle, radius), _): (Family, (Vec3, f32), f32)| {
            let home = homes[family as usize];
            is_within(middle, radius + COMES)
                || home.is_some_and(|(middle, radius)| is_within(middle, radius.max(encounters().home_reach)))
        };
        self.lord.as_ref().is_some_and(reigns) || self.rest.is_some_and(rests)
    }
}

pub fn build(app: &mut App) {
    app.init_resource::<Throne>()
        .add_systems(OnEnter(AppState::InGame), begin)
        .add_systems(OnExit(AppState::InGame), |mut fight: ResMut<BossFight>| fight.0 = None)
        .add_systems(
            FixedUpdate,
            (attend, reign, show, call, succeed)
                .chain()
                .in_set(SimSet::Outcome)
                .after(suffer)
                .before(fall),
        )
        .add_systems(PostUpdate, begin_again.run_if(on_message::<Respawn>));
}

fn flat(way: Vec3) -> Vec3 {
    way.with_y(0.0)
}

fn begin(mut throne: ResMut<Throne>, mut fight: ResMut<BossFight>, game: Option<Res<Game>>) {
    *throne = Throne::new(game.map_or(0, |game| game.0.seed));
    fight.0 = None;
}

/// The hero goes on from an altar. Whoever has not beaten the lord finds him whole again.
fn begin_again(mut throne: ResMut<Throne>, mut fight: ResMut<BossFight>) {
    throne.lord = None;
    fight.0 = None;
}

/// Takes over a lord who has been put anywhere to try him out. He knows where the hero is.
pub fn enthrone(world: &mut World, own: Entity, prey: Vec3) {
    let Some(mut foe) = world.get_mut::<Foe>(own) else {
        return;
    };
    foe.brain.alarm(prey);
    let (kind, role) = (foe.kind, foe.role);
    let court = COURTS.iter().find(|court| court.lord == kind);
    if let (Some(court), Role::Reigns(middle)) = (court, role) {
        world.resource_mut::<Throne>().lord = Some(Lord::new(court, own, (middle, MAKESHIFT), None));
    }
}

impl Lord {
    fn new(court: &'static Court, own: Entity, (middle, radius): (Vec3, f32), guest: Option<Vec3>) -> Self {
        Self {
            court,
            own,
            middle,
            radius,
            guest,
            calm: 0.0,
            calls: Vec::new(),
            steps: 0,
            struck: 0.0,
            breaths: 0,
        }
    }

    fn is_inside(&self, feet: Vec3) -> bool {
        flat(feet - self.middle).length() < self.radius
    }
}

/// Lets a lord come into the middle of his arena while the hero is still far away, and lets him go when nobody is there any more.
fn attend(
    mut commands: Commands,
    mut arena: ResMut<Arena>,
    mut throne: ResMut<Throne>,
    ready: Res<Ready>,
    realm: Res<Realm>,
    game: Res<Game>,
    heroes: Query<&Body, (With<Hero>, Without<Foe>)>,
    foes: Query<&Foe>,
) {
    if let Some((.., left)) = &mut throne.rest {
        *left -= STEP_SECONDS;
        if *left <= 0.0 {
            throne.rest = None;
        }
    }
    let Ok(hero) = heroes.single() else {
        return;
    };
    let feet = hero.mover.feet;
    if let Some(lord) = &throne.lord {
        let Ok(foe) = foes.get(lord.own) else {
            throne.lord = None;
            return;
        };
        let is_left = flat(feet - lord.middle).length() > lord.radius + COMES + GOES;
        if is_left && matches!(foe.brain.mood(), Mood::Guard) {
            commands.entity(lord.own).despawn();
            throne.lord = None;
        }
        return;
    }
    let landmarks = &realm.places.landmarks;
    let near = COURTS.iter().find_map(|court| {
        let arena = landmarks.iter().find(|landmark| landmark.name == court.arena)?;
        let is_near = flat(feet - arena.center).length() < arena.radius + COMES;
        let is_due = is_near && !game.0.has_beaten(court.lord) && ready.0.contains(&court.lord);
        is_due.then_some((court, arena))
    });
    let Some((court, place)) = near else {
        return;
    };
    let middle = place.center;
    let middle = middle.with_y(realm.solids.ground(middle.x, middle.z));
    let own = appear(
        &mut commands,
        &mut arena,
        (court.lord, game.0.seed),
        (trial(game.0.difficulty), game.0.level),
        middle + rise(court.lord),
        flat(feet - middle),
        Role::Reigns(middle),
    );
    let mut lord = Lord::new(court, own, (middle, place.radius), None);
    lord.guest = lord.is_inside(feet).then_some(feet);
    throne.lord = Some(lord);
}

/// What is told to the rest of the game.
#[derive(bevy::ecs::system::SystemParam)]
struct News<'w> {
    banners: MessageWriter<'w, Banner>,
    sounds: MessageWriter<'w, PlaySound>,
    shakes: MessageWriter<'w, Shake>,
    strikes: MessageWriter<'w, Strike>,
    bursts: MessageWriter<'w, Burst>,
    keep: MessageWriter<'w, Keep>,
}

/// Wakes him up, lets him roar and heal, and says whether the hero fights him now.
fn reign(
    mut commands: Commands,
    mut arena: ResMut<Arena>,
    mut throne: ResMut<Throne>,
    mut fight: ResMut<BossFight>,
    game: Res<Game>,
    heroes: Query<(Entity, &Body, &Life), (With<Hero>, Without<Foe>)>,
    mut foes: Query<(Entity, &mut Foe, &Body, &Life, &mut Conditions, &mut Act)>,
    mut news: News,
) {
    let Some(lord) = &mut throne.lord else {
        if fight.0.is_some() {
            fight.0 = None;
        }
        return;
    };
    let hero = heroes.iter().find(|(.., life)| life.now > 0.0);
    let hero = hero.map(|(own, body, _)| (own, body.mover.feet));
    let Ok((_, mut foe, body, life, mut conditions, _)) = foes.get_mut(lord.own) else {
        return;
    };
    if foe.is_down() {
        return;
    }
    if foe.brain.is_alert() {
        lord.guest = None;
    } else if let Some((_, feet)) = hero {
        let has_stirred = lord.guest.is_none_or(|from| flat(feet - from).length() > STIRS);
        if has_stirred {
            lord.guest = None;
            if lord.is_inside(feet) {
                foe.brain.alarm(feet);
            }
        }
    }
    if let Some(phase) = foe.plan.roars {
        let (at, mouth) = (body.mover.feet, body.mover.head());
        news.sounds.write(PlaySound {
            sound: Sound::Voice(foe.kind),
            at: Some(mouth),
        });
        news.bursts.write(Burst {
            effect: Effect::Shockwave,
            at,
            toward: Vec3::X * ROARS,
        });
        if let Some((prey, feet)) = hero {
            let away = flat(feet - at);
            news.shakes.write(Shake(0.6 * (1.0 - away.length() / 40.0).max(0.0)));
            if away.length() < ROARS {
                let away = away.normalize_or(body.forward());
                news.strikes.write(Strike {
                    to: prey,
                    by: Some(lord.own),
                    damage: 0.0,
                    harm: Harm::Blunt,
                    at: feet + Vec3::Y,
                    push: away * THROWS.0 + Vec3::Y * THROWS.1,
                    stun: 0.0,
                });
            }
        }
        if phase == 0 {
            news.banners.write(Banner { text: lord.court.wakes });
        }
        lord.calls.extend(species(foe.kind).helpers(phase, game.0.difficulty));
        lord.steps = 0;
    }
    let is_calm = matches!(foe.brain.mood(), Mood::Guard | Mood::Return);
    lord.calm = if is_calm { lord.calm + STEP_SECONDS } else { 0.0 };
    let has_ended = is_calm && (fight.0.is_none() || lord.calm > CALMS);
    if has_ended && life.now < life.full {
        // `ts_combat` counts this down once before it looks, as it does with the armour.
        conditions.healing = conditions.healing.max(ARMOUR);
        conditions.healing_rate = conditions.healing_rate.max(HEALS);
    }
    let now = (!has_ended).then_some(lord.own);
    if fight.0 == now {
        return;
    }
    fight.0 = now;
    if has_ended {
        lord.calls.clear();
        dismiss(
            &mut commands,
            &mut arena,
            foes.iter_mut().map(|(own, foe, .., act)| (own, foe, act)),
        );
    }
}

/// Lets the player see how far his great blows reach: a ring for those that go all around him, and drops of venom for the breath of a mouth.
fn show(mut throne: ResMut<Throne>, foes: Query<(&Foe, &Body)>, mut bursts: MessageWriter<Burst>) {
    let Some(lord) = &mut throne.lord else {
        return;
    };
    let Ok((foe, body)) = foes.get(lord.own) else {
        return;
    };
    let Mood::Strike(index) = foe.brain.mood() else {
        (lord.struck, lord.breaths) = (0.0, 0);
        return;
    };
    let attack = &species(foe.kind).attacks[usize::from(index)];
    let Form::Swipe { arc } = attack.form else {
        return;
    };
    let (feet, shape) = (body.mover.feet, body.mover.shape);
    let share = foe.brain.share();
    let before = std::mem::replace(&mut lord.struck, share);
    if arc > 2.0 && before < LANDS && share >= LANDS {
        bursts.write(Burst {
            effect: Effect::Shockwave,
            at: feet,
            toward: Vec3::X * attack.reach.1,
        });
    }
    if attack.harm == Nature::Venom && share < 0.85 {
        lord.breaths += 1;
        if !lord.breaths.is_multiple_of(3) {
            return;
        }
        // The cloud rolls outwards until the blow lands, and hangs in the air then.
        let count = (lord.breaths / 3) as f32;
        let nearer = (count * 0.618).fract() * if share < LANDS { 0.3 } else { 0.8 };
        let far = attack.reach.1 * (share / LANDS).min(1.0) * (1.0 - nearer);
        let aside = arc * ((count * 0.414).fract() - 0.5);
        let way = Quat::from_rotation_y(aside) * body.forward();
        let sinks = far / attack.reach.1;
        let at = feet + way * (0.7 * shape.radius + far);
        bursts.write(Burst {
            effect: Effect::Hit(Harm::Venom),
            at: at + Vec3::Y * (0.44 * shape.height).lerp(0.8, sinks),
            toward: way * (0.8 + 0.6 * sinks),
        });
        if lord.breaths.is_multiple_of(2) {
            bursts.write(Burst {
                effect: Effect::Dust,
                at,
                toward: Vec3::Y * 1.2,
            });
        }
    }
}

/// Those who have helped a lord go with him.
fn dismiss<'a>(
    commands: &mut Commands,
    arena: &mut Arena,
    foes: impl Iterator<Item = (Entity, Mut<'a, Foe>, Mut<'a, Act>)>,
) {
    for (own, mut foe, mut act) in foes {
        if foe.role == Role::Helps && !foe.is_down() {
            foe.collapse(commands, own, &mut act, &mut arena.turns);
        }
    }
}

/// Lets those whom he has called come in at the rim one after the other, or out of the ground.
fn call(
    mut commands: Commands,
    mut arena: ResMut<Arena>,
    mut throne: ResMut<Throne>,
    ready: Res<Ready>,
    realm: Res<Realm>,
    game: Res<Game>,
    heroes: Query<&Body, (With<Hero>, Without<Foe>)>,
    foes: Query<&Foe>,
    cameras: Query<&Transform, With<MainCamera>>,
) {
    let Throne { lord, rng, .. } = &mut *throne;
    let (Some(lord), Ok(hero)) = (lord, heroes.single()) else {
        return;
    };
    let Some(&kind) = lord.calls.first() else {
        return;
    };
    lord.steps += 1;
    let alive = || foes.iter().filter(|foe| !foe.is_down());
    let helpers = alive().filter(|foe| foe.role == Role::Helps).count();
    if lord.steps % LOOKS != 1 || helpers >= HELPERS || alive().count() >= encounters().most {
        return;
    }
    // Whoever has no body yet sends the eldest of the family.
    let kind = if ready.0.contains(&kind) { kind } else { kind.elder() };
    let body = species(kind);
    let size = (body.radius, body.height);
    let hiding = hiding(hero, cameras.iter().next());
    let Arena { field, nearby, .. } = &mut *arena;
    let place = if let Comes::Rises { ring, .. } = body.comes {
        below(&realm, (field, nearby), rng, &hiding, (body, ring))
    } else {
        let ring = (lord.radius + RIM.0, lord.radius + RIM.1);
        let mut find = |will_do: bool| {
            beside(&realm.solids, field, rng, lord.middle, ring, body.radius, |place| {
                !is_at_altar(place, &realm.places.altars)
                    && (will_do || !hiding.sees(&realm.solids, nearby, place + rise(kind), size))
            })
        };
        let place = find(false);
        place.or_else(|| (lord.steps > SHY).then(|| find(true)).flatten())
    };
    let Some(place) = place else {
        return;
    };
    let from = place + rise(kind);
    appear(
        &mut commands,
        &mut arena,
        (kind, game.0.seed),
        (trial(game.0.difficulty), game.0.level),
        from,
        hero.mover.feet - from,
        Role::Helps,
    );
    lord.calls.remove(0);
    lord.steps = 0;
}

/// He has fallen, once and for all.
fn succeed(
    mut commands: Commands,
    mut arena: ResMut<Arena>,
    mut throne: ResMut<Throne>,
    mut fight: ResMut<BossFight>,
    mut game: ResMut<Game>,
    mut foes: Query<(Entity, &mut Foe, &mut Act)>,
    mut news: News,
) {
    let Some(lord) = &throne.lord else {
        return;
    };
    if !foes.get(lord.own).is_ok_and(|(_, foe, _)| foe.is_down()) {
        return;
    }
    let kind = lord.court.lord;
    game.0.beat(kind);
    news.banners.write(Banner { text: lord.court.falls });
    news.keep.write(Keep);
    let place = (lord.middle, lord.radius);
    throne.rest = Some((kind.family(), place, RESTS * trial(game.0.difficulty).calm));
    throne.lord = None;
    fight.0 = None;
    dismiss(&mut commands, &mut arena, foes.iter_mut());
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use ts_ai::Form;
    use ts_collision::{Capsule, Solids};
    use ts_contracts::{Landmark, Places};
    use ts_core::Difficulty;

    use super::*;
    use crate::stand_in::Errand;
    use crate::trials::{Heard, blow, conditions, fair_game, hero, missed, mood, seconds, switch};

    /// As the landmark of an arena in the game: `Place::ARENA` in `ts_worldgen`, not the radius of its place in `world.ron`. It has to stay below
    /// the way from his post on which a lord follows (0.8 of his leash, 19.2 m), or he gives up inside of his arena.
    const RADIUS: f32 = 18.0;
    const PILLARS: usize = 5;

    fn pillar(index: usize) -> Vec3 {
        let angle = index as f32 / PILLARS as f32 * std::f32::consts::TAU;
        10.0 * Vec3::new(angle.sin(), 0.0, angle.cos())
    }

    /// The arena of this lord on open ground, far from everything else. Everybody has a body.
    fn arena(name: &'static str, difficulty: Difficulty) -> App {
        let mut app = fair_game();
        app.world_mut().resource_mut::<Game>().0.difficulty = difficulty;
        let pillars = (0..PILLARS).map(|index| Capsule::new(pillar(index), pillar(index) + Vec3::Y * 5.5, 0.7));
        let landmark = |name, center, radius| Landmark { name, center, radius };
        let places = Places {
            seeds: [Vec3::splat(1e4); 3],
            landmarks: vec![
                landmark("luogo-tana", Vec3::X * 1e4, 80.0),
                landmark(name, Vec3::ZERO, RADIUS),
            ],
            ..default()
        };
        let solids = Solids::new(240.0, 121, |_, _| 0.0, pillars.collect(), vec![]);
        app.insert_resource(Realm { solids, places })
            .insert_resource(Ready(EnemyKind::ALL.to_vec()));
        app
    }

    /// The hero stands so many metres from the middle, south of it.
    fn guest(app: &mut App, apart: f32) -> Entity {
        hero(app, Vec3::new(0.0, 0.01, apart), 1e6)
    }

    fn fights(app: &App) -> Option<Entity> {
        app.world().resource::<BossFight>().0
    }

    fn lord(app: &mut App) -> Option<Entity> {
        let world = app.world_mut();
        let mut foes = world.query::<(Entity, &Foe)>();
        let lords: Vec<Entity> = foes
            .iter(world)
            .filter(|(_, foe)| foe.kind.is_boss())
            .map(|(own, _)| own)
            .collect();
        assert!(lords.len() <= 1, "{lords:?}");
        lords.first().copied()
    }

    /// Everybody who stands and is not a lord.
    fn others(app: &mut App) -> Vec<EnemyKind> {
        let world = app.world_mut();
        let mut foes = world.query::<&Foe>();
        let others = foes.iter(world).filter(|foe| !foe.is_down() && !foe.kind.is_boss());
        others.map(|foe| foe.kind).collect()
    }

    fn feet(app: &App, who: Entity) -> Vec3 {
        app.world().get::<Body>(who).expect("it is there").mover.feet
    }

    fn put(app: &mut App, who: Entity, at: Vec3) {
        let mut body = app.world_mut().get_mut::<Body>(who).expect("it is there");
        body.mover.feet = at;
    }

    fn share(app: &App, who: Entity) -> f32 {
        let life = app.world().get::<Life>(who).expect("it is there");
        life.now / life.full
    }

    fn banners(app: &mut App) -> Vec<&'static str> {
        std::mem::take(&mut app.world_mut().resource_mut::<Heard>().banners)
    }

    /// Strikes until only this share of his life is left.
    fn weaken(app: &mut App, lord: Entity, left: f32) {
        while share(app, lord) > left {
            let full = app.world().get::<Life>(lord).map_or(0.0, |life| life.full);
            let missing = (share(app, lord) - left) * full + 1.0;
            blow(app, lord, missing.min(0.05 * full));
            app.update();
        }
    }

    fn go(app: &mut App, velocity: Vec3) {
        app.world_mut().resource_mut::<Errand>().go = velocity;
    }

    #[test]
    fn a_lord_waits_until_the_hero_crosses_the_rim() {
        for court in &COURTS {
            let mut app = arena(court.arena, Difficulty::Facile);
            let prey = guest(&mut app, RADIUS + COMES + 3.0);
            seconds(&mut app, 0.5);
            assert_eq!(lord(&mut app), None);
            put(&mut app, prey, Vec3::Z * (RADIUS + 30.0));
            seconds(&mut app, 20.0);
            let own = lord(&mut app).expect("he waits");
            assert!(flat(feet(&app, own)).length() < 0.1, "at {}", feet(&app, own));
            let looks = app.world().get::<Body>(own).map(Body::forward);
            assert!(looks.is_some_and(|looks| looks.dot(Vec3::Z) > 0.95), "{looks:?}");
            assert_eq!((mood(&app, own), fights(&app)), (Mood::Guard, None));
            assert_eq!(banners(&mut app), [""; 0]);
            // He runs around the arena, and that does not wake him either.
            for step in 0..300 {
                let around = Quat::from_rotation_y(step as f32 / 100.0) * Vec3::Z;
                put(&mut app, prey, around * (RADIUS + 1.0));
                app.update();
            }
            assert_eq!(fights(&app), None);
            let inwards = flat(-feet(&app, prey)).normalize();
            go(&mut app, inwards * 5.0);
            while fights(&app).is_none() {
                app.update();
                let apart = flat(feet(&app, prey)).length();
                assert!(apart > RADIUS - 0.5, "{:?} still sleeps, {apart} m away", court.lord);
            }
            assert!(flat(feet(&app, prey)).length() < RADIUS);
            app.update();
            assert_eq!((fights(&app), mood(&app, own)), (Some(own), Mood::Roar(0)));
            assert_eq!(banners(&mut app), [court.wakes]);
        }
    }

    #[test]
    fn a_blow_from_afar_wakes_him_up_and_the_noise_of_others_does_not() {
        let mut app = arena(COURTS[1].arena, Difficulty::Medio);
        let prey = guest(&mut app, RADIUS + 5.0);
        seconds(&mut app, 0.5);
        let own = lord(&mut app).expect("he waits");
        let from = Vec3::new(12.0, 0.05, 0.0);
        let other = crate::summon(app.world_mut(), EnemyKind::TrollDiFango, from, Vec3::Z);
        blow(&mut app, other, 1.0);
        seconds(&mut app, 3.0);
        assert_eq!((mood(&app, own), fights(&app)), (Mood::Guard, None));
        blow(&mut app, own, 1.0);
        seconds(&mut app, 0.1);
        assert_eq!(fights(&app), Some(own));
        assert!(flat(feet(&app, prey)).length() > RADIUS);
    }

    #[test]
    fn whoever_goes_on_inside_the_arena_may_look_around_first() {
        for strikes in [false, true] {
            let mut app = arena(COURTS[2].arena, Difficulty::Difficile);
            let prey = guest(&mut app, 9.0);
            seconds(&mut app, 10.0);
            let own = lord(&mut app).expect("he waits");
            assert_eq!((mood(&app, own), fights(&app)), (Mood::Guard, None));
            if strikes {
                blow(&mut app, own, 1.0);
            } else {
                put(&mut app, prey, Vec3::new(1.0, 0.01, 9.0));
                seconds(&mut app, 1.0);
                assert_eq!(fights(&app), None);
                put(&mut app, prey, Vec3::new(2.0, 0.01, 9.0));
            }
            seconds(&mut app, 0.1);
            assert_eq!(fights(&app), Some(own), "after a blow: {strikes}");
        }
    }

    #[test]
    fn without_an_arena_nobody_comes() {
        let mut app = arena("luogo-villaggio", Difficulty::Facile);
        guest(&mut app, 5.0);
        seconds(&mut app, 20.0);
        assert_eq!((lord(&mut app), fights(&app)), (None, None));
        // Nor does a lord whose body is not there.
        let mut app = arena(COURTS[0].arena, Difficulty::Facile);
        app.world_mut().resource_mut::<Ready>().0.retain(|kind| !kind.is_boss());
        guest(&mut app, 5.0);
        seconds(&mut app, 20.0);
        assert_eq!((lord(&mut app), fights(&app)), (None, None));
    }

    /// The blows of enemies.
    #[derive(Resource, Default)]
    struct Blows(Vec<Strike>);

    #[test]
    fn his_roar_throws_back_whoever_stands_before_him_and_costs_no_life() {
        for (apart, blows) in [(4.0, 1), (9.0, 0)] {
            let mut app = arena(COURTS[0].arena, Difficulty::Medio);
            let prey = guest(&mut app, apart);
            app.init_resource::<Blows>().add_systems(
                FixedUpdate,
                |mut blows: ResMut<Blows>, mut strikes: MessageReader<Strike>| {
                    blows.0.extend(strikes.read().filter(|strike| strike.by.is_some()));
                },
            );
            seconds(&mut app, 0.5);
            let own = lord(&mut app).expect("he waits");
            blow(&mut app, own, 1.0);
            seconds(&mut app, 1.0);
            assert_eq!(mood(&app, own), Mood::Roar(0));
            let heard = &app.world().resource::<Blows>().0;
            assert_eq!(heard.len(), blows, "{apart} m away");
            for strike in heard {
                assert_eq!((strike.to, strike.damage), (prey, 0.0));
                assert!(strike.push.z > 5.0 && strike.push.y > 0.0, "{strike:?}");
            }
            let life = app.world().get::<Life>(prey).map(|life| life.now);
            assert_eq!(life, Some(1e6));
        }
    }

    #[test]
    fn a_lord_who_is_left_heals_and_begins_anew() {
        for difficulty in [Difficulty::Facile, Difficulty::Difficile] {
            let mut app = arena(COURTS[0].arena, difficulty);
            let prey = guest(&mut app, 12.0);
            conditions(&mut app, prey).untouchable = 1e6;
            seconds(&mut app, 0.5);
            let own = lord(&mut app).expect("he waits");
            weaken(&mut app, own, 0.6);
            seconds(&mut app, 6.0);
            let helpers = others(&mut app).len();
            assert_eq!(helpers, if difficulty == Difficulty::Facile { 1 } else { 3 });
            assert_eq!(banners(&mut app), [COURTS[0].wakes]);
            // He gets away. The lord goes home, those whom he has called leave, and his wounds close.
            put(&mut app, prey, Vec3::Z * 60.0);
            let mut steps = 0;
            while fights(&app).is_some() {
                app.update();
                steps += 1;
                assert!(steps < 25 * 60, "{:?} at {}", mood(&app, own), feet(&app, own));
            }
            assert_eq!(others(&mut app), []);
            let before = share(&app, own);
            assert!((0.55..0.66).contains(&before), "{before}");
            seconds(&mut app, 1.0);
            let healed = share(&app, own) - before;
            assert!((healed - HEALS).abs() < 0.01, "{healed} in a second");
            // Whoever comes back at once finds him as he has left him, more or less.
            seconds(&mut app, 0.5);
            put(&mut app, prey, Vec3::Z * 15.0);
            seconds(&mut app, 1.0);
            assert_eq!(fights(&app), Some(own));
            assert!(share(&app, own) < 0.85);
            assert_eq!(banners(&mut app), [""; 0], "the same fight goes on");
            put(&mut app, prey, Vec3::Z * 60.0);
            seconds(&mut app, 40.0);
            assert_eq!((share(&app, own), fights(&app)), (1.0, None));
            assert!(flat(feet(&app, own)).length() < 2.0 && mood(&app, own) == Mood::Guard);
            put(&mut app, prey, Vec3::Z * 15.0);
            seconds(&mut app, 1.0);
            assert_eq!((fights(&app), mood(&app, own)), (Some(own), Mood::Roar(0)));
            assert_eq!(banners(&mut app), [COURTS[0].wakes], "a new fight");
            // Far away nobody pays for him.
            put(&mut app, prey, Vec3::Z * (RADIUS + COMES + GOES + 1.0));
            seconds(&mut app, 40.0);
            assert_eq!(lord(&mut app), None);
        }
    }

    #[test]
    fn after_a_defeat_of_the_hero_the_lord_is_whole_again() {
        let mut app = arena(COURTS[1].arena, Difficulty::Medio);
        let prey = guest(&mut app, 12.0);
        conditions(&mut app, prey).untouchable = 1e6;
        seconds(&mut app, 0.5);
        let own = lord(&mut app).expect("he waits");
        weaken(&mut app, own, 0.5);
        seconds(&mut app, 4.0);
        assert!(!others(&mut app).is_empty());
        put(&mut app, prey, Vec3::Z * 40.0);
        app.world_mut().write_message(Respawn);
        app.update();
        assert_eq!(fights(&app), None);
        seconds(&mut app, 0.5);
        let new = lord(&mut app).expect("he waits again");
        assert!(new != own && share(&app, new) == 1.0 && others(&mut app).is_empty());
        assert_eq!((mood(&app, new), fights(&app)), (Mood::Guard, None));
    }

    #[test]
    fn a_lord_falls_once_is_saved_and_does_not_come_back() {
        for court in &COURTS {
            let mut app = arena(court.arena, Difficulty::Medio);
            let prey = guest(&mut app, 12.0);
            conditions(&mut app, prey).untouchable = 1e6;
            seconds(&mut app, 0.5);
            let own = lord(&mut app).expect("he waits");
            weaken(&mut app, own, 0.2);
            seconds(&mut app, 5.0);
            assert!(!app.world().resource::<Game>().0.has_beaten(court.lord));
            assert_eq!(app.world().resource::<Heard>().kept, 0);
            banners(&mut app);
            weaken(&mut app, own, 0.0);
            app.update();
            let game = &app.world().resource::<Game>().0;
            assert_eq!(game.bosses_defeated, 1 << court.lord.lord().expect("he is one"));
            let heard = app.world().resource::<Heard>();
            assert_eq!((heard.kept, heard.defeated, heard.vanished), (1, 1, 0));
            assert_eq!(banners(&mut app), [court.falls]);
            assert_eq!(fights(&app), None);
            assert_eq!(others(&mut app), [], "those who have helped him go with him");
            // He lies there for four seconds, longer than the others, and dissolves then.
            seconds(&mut app, 3.8);
            assert!(crate::foes::LIES > app.world().get::<Foe>(own).and_then(|foe| foe.down).unwrap_or(9.0));
            seconds(&mut app, 0.4);
            assert!(crate::foes::LIES <= app.world().get::<Foe>(own).and_then(|foe| foe.down).unwrap_or(0.0));
            seconds(&mut app, 1.0);
            assert_eq!(lord(&mut app), None);
            seconds(&mut app, 5.0);
            assert_eq!(lord(&mut app), None);
            // Nor in the saved game that goes on later, on another day.
            switch(&mut app, AppState::MainMenu);
            app.world_mut().despawn(prey);
            switch(&mut app, AppState::InGame);
            guest(&mut app, 12.0);
            seconds(&mut app, 5.0);
            assert_eq!((lord(&mut app), fights(&app)), (None, None));
            assert_eq!(app.world().resource::<Heard>().kept, 1);
        }
    }

    /// What has happened in a fight.
    #[derive(Default)]
    struct Fought {
        /// Every phase, and at which share of his life it began.
        phases: Vec<(u8, f32)>,
        /// The attacks that he has struck with, and those after which he stood open, with the longest time.
        struck: BTreeSet<u8>,
        open: BTreeMap<u8, f32>,
        /// Whom he has called, and how many of them were there at once at most.
        called: Vec<EnemyKind>,
        most: usize,
        /// The attacks that have shown a ring, and how many clouds of venom he has breathed.
        rings: BTreeSet<u8>,
        clouds: usize,
    }

    /// The hero gets out of every blow. He goes near and far and stands before pillars, until he has seen everything of a phase.
    fn fight(court: &Court, difficulty: Difficulty) -> Fought {
        let mut app = arena(court.arena, difficulty);
        let prey = guest(&mut app, 12.0);
        conditions(&mut app, prey).untouchable = 1e6;
        seconds(&mut app, 0.2);
        let own = lord(&mut app).expect("he waits");
        let species = species(court.lord);
        let mut fought = Fought::default();
        let mut known = BTreeSet::new();
        let mut rng = Rng::new(9, "hero");
        blow(&mut app, own, 1.0);
        for phase in 0..=species.phases.len() as u8 {
            if let Some(next) = phase.checked_sub(1) {
                weaken(&mut app, own, species.phases[usize::from(next)].below - 0.01);
            }
            let due: Vec<u8> = (0..species.attacks.len() as u8)
                .filter(|index| species.attacks[usize::from(*index)].phase <= phase)
                .collect();
            let calls = species.helpers(phase, difficulty).count() + fought.called.len();
            let mut again = BTreeSet::new();
            for step in 0..240 * 60 {
                if step % 240 == 0 {
                    // Behind him there is a pillar, or he is anywhere.
                    let middle = feet(&app, own);
                    let post = pillar(rng.below(PILLARS));
                    let anywhere = middle + rng.heading() * rng.range(1.5, 22.0);
                    let before = post + flat(middle - post).normalize_or(Vec3::X) * 1.4;
                    let at = if rng.chance(0.5) { before } else { anywhere };
                    put(&mut app, prey, flat(at).clamp_length_max(18.0) + Vec3::Y * 0.01);
                }
                app.update();
                if let Some(roars) = app.world().get::<Foe>(own).and_then(|foe| foe.plan.roars) {
                    fought.phases.push((roars, share(&app, own)));
                }
                let bursts = std::mem::take(&mut app.world_mut().resource_mut::<Heard>().bursts);
                if let Mood::Strike(index) = mood(&app, own) {
                    fought.struck.insert(index);
                    again.insert(index);
                    let attack = &species.attacks[usize::from(index)];
                    let (at, ahead) = app
                        .world()
                        .get::<Body>(own)
                        .map_or_else(Default::default, |body| (body.mover.feet, body.forward()));
                    for burst in bursts {
                        let way = flat(burst.at - at);
                        match burst.effect {
                            Effect::Shockwave => {
                                fought.rings.insert(index);
                                assert!((burst.toward.length() - attack.reach.1).abs() < 0.01, "{burst:?}");
                            }
                            Effect::Hit(Harm::Venom) => {
                                fought.clouds += 1;
                                // Where it can be seen it also burns.
                                let Form::Swipe { arc } = attack.form else {
                                    panic!("{:?} breathes {attack:?}", court.lord);
                                };
                                let reach = attack.reach.1 + species.radius;
                                assert!(way.length() < reach + 0.5, "{} m away", way.length());
                                let aside = way.angle_between(ahead);
                                assert!(aside < 0.5 * arc + 0.1, "{aside} aside");
                            }
                            _ => {}
                        }
                    }
                }
                let left = conditions(&mut app, own).exposed;
                if let Some(index) = missed(&app, own).filter(|_| left > 0.0) {
                    let longest = fought.open.entry(index).or_default();
                    *longest = longest.max(left);
                }
                let world = app.world_mut();
                let mut foes = world.query::<(Entity, &Foe)>();
                let mut here = 0;
                for (helper, foe) in foes.iter(world).filter(|(_, foe)| foe.role == Role::Helps) {
                    here += usize::from(!foe.is_down());
                    if known.insert(helper) {
                        fought.called.push(foe.kind);
                    }
                }
                fought.most = fought.most.max(here);
                let is_open_after_all = again.iter().all(|index| {
                    let attack = &species.attacks[usize::from(*index)];
                    let crash = match attack.form {
                        Form::Charge { crash, .. } => crash,
                        _ => 0.0,
                    };
                    let longest = fought.open.get(index).copied().unwrap_or(0.0);
                    attack.exposes == 0.0 || longest > attack.exposes.max(crash) - 0.1
                });
                let is_here = fought.called.len() == calls || here >= HELPERS;
                if again.len() == due.len() && is_open_after_all && is_here {
                    break;
                }
            }
        }
        weaken(&mut app, own, 0.0);
        app.update();
        assert!(app.world().resource::<Game>().0.has_beaten(court.lord));
        fought
    }

    #[test]
    fn a_whole_fight_has_every_phase_every_call_and_every_opening() {
        std::thread::scope(|scope| {
            for court in &COURTS {
                for difficulty in Difficulty::ALL {
                    scope.spawn(move || {
                        let fought = fight(court, *difficulty);
                        let species = species(court.lord);
                        let what = format!("{:?}, {difficulty:?}", court.lord);
                        let phases: Vec<u8> = fought.phases.iter().map(|(phase, _)| *phase).collect();
                        assert_eq!(phases, [0, 1, 2], "{what}");
                        for ((_, share), phase) in fought.phases.iter().skip(1).zip(&species.phases) {
                            assert!((phase.below - 0.12..phase.below).contains(share), "{what}: at {share}");
                        }
                        assert!(
                            fought.struck.iter().copied().eq(0..species.attacks.len() as u8),
                            "{what}"
                        );
                        let mut called: Vec<_> = [1, 2]
                            .into_iter()
                            .flat_map(|phase| species.helpers(phase, *difficulty))
                            .collect();
                        // With three beside him already he has to wait for the next.
                        called.truncate(HELPERS);
                        assert_eq!(fought.called, called, "{what}");
                        assert!(fought.most <= HELPERS, "{what}: {} helpers", fought.most);
                        let attacks = (0..).zip(&species.attacks);
                        let rings =
                            attacks.filter(|(_, attack)| matches!(attack.form, Form::Swipe { arc } if arc > 2.0));
                        assert!(rings.map(|(index, _)| index).eq(fought.rings.iter().copied()), "{what}");
                        let breathes = species.attacks.iter().any(|attack| attack.harm == Nature::Venom);
                        assert_eq!(fought.clouds > 5, breathes, "{what}: {} clouds", fought.clouds);
                        for (index, attack) in species.attacks.iter().enumerate() {
                            let longest = fought.open.get(&(index as u8)).copied().unwrap_or(0.0);
                            let expected = match attack.form {
                                Form::Charge { crash, .. } => crash.max(attack.exposes),
                                _ => attack.exposes,
                            };
                            assert!(
                                (longest - expected).abs() < 0.1,
                                "{what}: attack {index} opens for {longest} s"
                            );
                        }
                    });
                }
            }
        });
    }

    #[test]
    fn ambushes_and_guards_leave_the_two_of_them_alone() {
        let mut app = arena(COURTS[2].arena, Difficulty::Difficile);
        // A seed right beside the arena.
        app.world_mut().resource_mut::<Realm>().places.seeds[0] = Vec3::new(0.0, 0.0, -38.0);
        let prey = guest(&mut app, 12.0);
        conditions(&mut app, prey).untouchable = 1e6;
        crate::ambush::call(app.world_mut(), vec![EnemyKind::RagnoTessitore]);
        seconds(&mut app, 0.05);
        let own = lord(&mut app).expect("he waits");
        blow(&mut app, own, 1.0);
        seconds(&mut app, 0.05);
        let guards = others(&mut app);
        assert!(guards.iter().all(|kind| *kind == EnemyKind::TrollDiFango), "{guards:?}");
        for _ in 0..4 {
            crate::ambush::call(app.world_mut(), vec![EnemyKind::RagnoTessitore]);
            seconds(&mut app, 20.0);
            assert_eq!(fights(&app), Some(own));
            assert_eq!(others(&mut app).len(), guards.len(), "somebody else has come");
        }
        weaken(&mut app, own, 0.0);
        let calm = trial(Difficulty::Difficile).calm;
        banners(&mut app);
        // Now the guards of the seed come, but no ambush for two times as long as usual.
        put(&mut app, prey, Vec3::Z * 25.0);
        seconds(&mut app, RESTS * calm - 5.0);
        assert!(!banners(&mut app).contains(&"avviso-imboscata"));
    }

    /// A pond in which the water is so deep, and how often it splashes under whoever comes through it to the hero.
    fn splashes(kind: EnemyKind, depth: f32) -> Vec<Burst> {
        let mut app = arena("luogo-villaggio", Difficulty::Medio);
        let pond = move |x: f32, _: f32| (x < -4.0).then_some(depth);
        let solids = Solids::new(240.0, 121, |_, _| 0.0, vec![], vec![]).with_water(pond);
        app.world_mut().resource_mut::<Realm>().solids = solids;
        guest(&mut app, 0.0);
        crate::summon(app.world_mut(), kind, Vec3::new(-30.0, 0.05, 0.0), Vec3::X);
        seconds(&mut app, 9.0);
        let bursts = std::mem::take(&mut app.world_mut().resource_mut::<Heard>().bursts);
        let splashes = bursts
            .into_iter()
            .filter(|burst| matches!(burst.effect, Effect::Splash));
        splashes.collect()
    }

    #[test]
    fn whoever_walks_through_water_splashes() {
        for kind in [
            EnemyKind::TrollDiFango,
            EnemyKind::RagnoTessitore,
            EnemyKind::Mapinguari,
        ] {
            let bursts = splashes(kind, 0.4);
            // About twice a second while he walks, not in every step. A lord roars first.
            assert!((5..=21).contains(&bursts.len()), "{kind:?}: {}", bursts.len());
            for burst in &bursts {
                assert!((burst.at.y - 0.4).abs() < 0.01 && burst.at.x < -4.0, "{burst:?}");
            }
            // The first one comes when he gets in, the others only while he moves.
            let mut others = bursts.iter().skip(1).map(|burst| burst.toward.length());
            assert!(others.clone().all(|speed| speed > 0.5) && others.any(|speed| speed > 1.0));
            assert_eq!(splashes(kind, 0.03).len(), 0, "{kind:?} in a film of water");
        }
        assert_eq!(
            splashes(EnemyKind::DroneSegatore, 0.4).len(),
            0,
            "a drone flies over it"
        );
    }
}
