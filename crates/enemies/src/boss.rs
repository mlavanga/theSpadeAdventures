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

/// What the lords look like: only for a program that shows something.
pub fn dress(app: &mut App) {
    guise::build(app);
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

/// What the lords wear as long as they have no bodies of their own in `kinds`: the body of somebody smaller in their size, painted anew and with
/// more on it. It is made out of the file of that body while the game is loading. They move like him, but more slowly, as heavy things do.
mod guise {
    use std::collections::BTreeMap;

    use bevy::mesh::VertexAttributeValues;
    use bevy::prelude::*;
    use bevy::tasks::futures::check_ready;
    use ts_ai::{Attack, Form, LANDS, Mood, species};
    use ts_contracts::Loading;
    use ts_core::{EnemyKind, Rng};

    use crate::body::{Baked, Coming, fetch};
    use crate::kinds::{self, BODIES, Ready};
    use crate::noise::{layers, step};
    use crate::rig::{Model, Motion, Now, Signs};
    use crate::shape::{Hold, Look, Point, Ring, Shape};

    /// Name of this part on the loading screen, and seconds after which nobody waits for it any longer.
    const PART: &str = "lords";
    const QUIET: f32 = 60.0;
    /// The others go first. If one of them does not come, the lords wait for him for so many seconds.
    const POLITE: f32 = 1.5;

    /// Who lends his body to a lord, how often the painted surface repeats per metre of it, and what becomes of it.
    struct Guise {
        lord: EnemyKind,
        wears: EnemyKind,
        grain: f32,
        dress: fn(&mut Stuff),
    }

    const GUISES: [Guise; 3] = [
        Guise {
            lord: EnemyKind::Mapinguari,
            wears: EnemyKind::TrollDiFango,
            grain: 3.0,
            dress: beast,
        },
        Guise {
            lord: EnemyKind::ColossoDisboscatore,
            wears: EnemyKind::SentinellaTrivella,
            grain: 2.6,
            dress: harvester,
        },
        Guise {
            lord: EnemyKind::ReDellaFangaia,
            wears: EnemyKind::TrollDiFango,
            grain: 1.8,
            dress: king,
        },
    ];

    impl Guise {
        /// How many times larger he is than the owner of the body.
        fn size(&self) -> f32 {
            species(self.lord).height / species(self.wears).height
        }
    }

    /// A body whose points can be changed.
    #[derive(Clone)]
    struct Stuff {
        shape: Shape,
        bind: Vec<Transform>,
        missile: Option<Shape>,
        splash: Option<Shape>,
    }

    /// The bodies that are on their way or waiting to be put on.
    #[derive(Resource)]
    struct Wardrobe {
        files: Vec<(EnemyKind, Coming)>,
        due: Vec<(&'static Guise, Stuff)>,
        seconds: f32,
        /// How many of the others are dressed, and for how long nobody has been added.
        others: (usize, f32),
    }

    pub fn build(app: &mut App) {
        let mut wanted: Vec<EnemyKind> = guises().map(|guise| guise.wears).collect();
        wanted.sort();
        wanted.dedup();
        if wanted.is_empty() {
            return;
        }
        let server = app.world().resource::<AssetServer>();
        let files = wanted.iter().map(|kind| (*kind, fetch(server, *kind))).collect();
        if let Some(mut loading) = app.world_mut().get_resource_mut::<Loading>() {
            loading.report(PART, 0.0);
        }
        app.insert_resource(Wardrobe {
            files,
            due: Vec::new(),
            seconds: 0.0,
            others: (0, 0.0),
        })
        .add_systems(Update, dress.run_if(resource_exists::<Wardrobe>));
    }

    /// Whoever has a body of his own needs none.
    fn guises() -> impl Iterator<Item = &'static Guise> {
        GUISES
            .iter()
            .filter(|guise| BODIES.contains(&guise.wears) && !BODIES.contains(&guise.lord))
    }

    /// Dresses one lord per frame as soon as his body is there.
    fn dress(world: &mut World) {
        let delta = world.resource::<Time>().delta_secs();
        let is_over = world.resource_scope(|world, mut wardrobe: Mut<Wardrobe>| {
            let Wardrobe {
                files,
                due,
                seconds,
                others,
            } = &mut *wardrobe;
            *seconds += delta;
            files.retain_mut(|(kind, file)| {
                let Some(body) = check_ready(file) else {
                    return true;
                };
                match body.map(|body| Stuff::new(&body)) {
                    Ok(Some(stuff)) => {
                        let theirs = guises().filter(|guise| guise.wears == *kind);
                        due.extend(theirs.map(|guise| (guise, stuff.clone())));
                    }
                    Ok(None) => error!("no lord can wear the body of {kind:?}"),
                    Err(why) => error!("no lord in the body of {kind:?}: {why}"),
                }
                false
            });
            let ready = &world.resource::<Ready>().0;
            let here = ready.iter().filter(|kind| BODIES.contains(kind)).count();
            *others = if others.0 == here {
                (here, others.1 + delta)
            } else {
                (here, 0.0)
            };
            let is_turn = here == BODIES.len() || others.1 > POLITE;
            let is_ready = |wears: &EnemyKind| ready.contains(wears) || others.1 > POLITE;
            let next = due.iter().position(|(guise, _)| is_turn && is_ready(&guise.wears));
            if let Some((guise, mut stuff)) = next.map(|next| due.swap_remove(next)) {
                (guise.dress)(&mut stuff);
                let model = Model {
                    shape: stuff.shape,
                    grain: guise.grain,
                    bind: stuff.bind,
                    missile: stuff.missile,
                    splash: stuff.splash,
                };
                let triangles = model.shape.triangles.len();
                match crate::try_on(world, guise.lord, &model, || Box::new(Giant::new(guise))) {
                    Ok(()) => debug!("{:?} has {triangles} triangles", guise.lord),
                    Err(why) => error!("no {:?} in this game: {why}", guise.lord),
                }
            }
            let share = 1.0 - (files.len() + due.len()) as f32 / GUISES.len() as f32;
            let is_over = files.is_empty() && due.is_empty();
            if let Some(mut loading) = world.get_resource_mut::<Loading>() {
                loading.report(PART, if *seconds > QUIET { 1.0 } else { share.clamp(0.0, 1.0) });
            }
            is_over
        });
        if is_over {
            world.remove_resource::<Wardrobe>();
        }
    }

    impl Stuff {
        fn new(body: &Baked) -> Option<Self> {
            let thing = |mesh: &Option<Mesh>| mesh.as_ref().and_then(read);
            Some(Self {
                shape: read(&body.mesh)?,
                bind: body.bind.clone(),
                missile: thing(&body.missile),
                splash: thing(&body.splash),
            })
        }
    }

    /// The way back from `shape::mesh`.
    fn read(mesh: &Mesh) -> Option<Shape> {
        use VertexAttributeValues::{Float32x2, Float32x3, Float32x4, Uint16x4};
        let Some(Float32x3(places)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION.id) else {
            return None;
        };
        let Some(Float32x3(normals)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL.id) else {
            return None;
        };
        let Some(Float32x4(tints)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR.id) else {
            return None;
        };
        let Some(Float32x2(finishes)) = mesh.attribute(Mesh::ATTRIBUTE_UV_1.id) else {
            return None;
        };
        // What is thrown has no bones.
        let holds = match (
            mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX.id),
            mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT.id),
        ) {
            (Some(Uint16x4(bones)), Some(Float32x4(shares))) => Some((bones, shares)),
            _ => None,
        };
        let points = (0..places.len()).map(|i| Point {
            at: places[i].into(),
            normal: normals[i].into(),
            look: crate::skin::look(Vec4::from(tints[i]).truncate(), finishes[i].into()),
            hold: holds.map_or(Hold::by(0), |(bones, shares)| Hold {
                bones: bones[i],
                shares: shares[i],
            }),
        });
        let corners: Vec<u32> = mesh.indices()?.iter().map(|corner| corner as u32).collect();
        Some(Shape {
            points: points.collect(),
            triangles: corners.as_chunks().0.to_vec(),
        })
    }

    /// Leaves only the body itself with its claws and teeth: takes off everything that shines, belts and mushrooms, which are redder than skin,
    /// and small stuff such as strands of moss.
    fn strip(shape: &mut Shape) {
        // Points at the same place belong together, also where the painted surface has a seam.
        let mut same = BTreeMap::new();
        let places = shape.points.iter().enumerate();
        let mut leader: Vec<usize> = places
            .map(|(index, point)| {
                let place = (point.at * 8_000.0).round().as_ivec3();
                *same.entry(place.to_array()).or_insert(index)
            })
            .collect();
        fn find(leader: &mut [usize], mut of: usize) -> usize {
            while leader[of] != of {
                leader[of] = leader[leader[of]];
                of = leader[of];
            }
            of
        }
        for corners in &shape.triangles {
            let [a, b, c] = corners.map(|corner| find(&mut leader, corner as usize));
            let low = a.min(b).min(c);
            (leader[a], leader[b], leader[c]) = (low, low, low);
        }
        // How many triangles a part has, the sum of its colours, and its brightest point.
        let mut parts = vec![(0, Vec3::ZERO, 0.0_f32); shape.points.len()];
        let part = |leader: &mut [usize], corners: &[u32; 3]| find(leader, corners[0] as usize);
        for corners in &shape.triangles {
            let look = shape.points[corners[0] as usize].look;
            let (count, tint, glow) = &mut parts[part(&mut leader, corners)];
            (*count, *tint, *glow) = (*count + 1, *tint + look.tint, glow.max(look.glow));
        }
        shape.triangles.retain(|corners| {
            let (count, tint, glow) = parts[part(&mut leader, corners)];
            count >= 20 && glow <= 0.0 && tint.x < 1.8 * tint.y
        });
        // Points that nobody needs do not get into the mesh.
    }

    /// The point of the surface that one sees from the front at this place across and up.
    fn front(shape: &Shape, x: f32, y: f32) -> Point {
        let near = |point: &&Point| (point.at.x - x).abs() < 0.06 && (point.at.y - y).abs() < 0.06;
        let used = shape
            .triangles
            .iter()
            .flatten()
            .map(|corner| &shape.points[*corner as usize]);
        let first = used.filter(near).min_by(|a, b| a.at.z.total_cmp(&b.at.z));
        first.copied().unwrap_or(Point {
            at: vec3(x, y, -0.4),
            normal: Vec3::NEG_Z,
            look: Look::new([80; 3], 0.9, 0.0),
            hold: Hold::by(1),
        })
    }

    /// Lowest and highest corner of what this bone holds.
    fn bounds(shape: &Shape, bone: usize) -> (Vec3, Vec3) {
        let held = shape
            .points
            .iter()
            .filter(|point| usize::from(point.hold.bones[0]) == bone && point.hold.shares[0] > 0.9);
        held.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), point| {
            (low.min(point.at), high.max(point.at))
        })
    }

    /// A strand of fur or moss.
    struct Strand {
        /// From its root to its tip.
        along: Vec3,
        width: f32,
        root: Look,
        tip: Look,
    }

    /// Lays strands over a surface, one on so many square metres. `strand` says what grows at a point, if anything does.
    fn grow(shape: &mut Shape, rng: &mut Rng, room: f32, strand: impl Fn(&Point, &mut Rng) -> Option<Strand>) {
        let mut left = 0.5 * room;
        for corners in shape.triangles.clone() {
            let [a, b, c] = corners.map(|corner| shape.points[corner as usize]);
            left -= 0.5 * (b.at - a.at).cross(c.at - a.at).length();
            while left < 0.0 {
                left += room;
                let (mut one, mut other) = (rng.unit(), rng.unit());
                if one + other > 1.0 {
                    (one, other) = (1.0 - one, 1.0 - other);
                }
                let at = a.at + (b.at - a.at) * one + (c.at - a.at) * other;
                let normal =
                    (a.normal + (b.normal - a.normal) * one + (c.normal - a.normal) * other).normalize_or(a.normal);
                let Some(Strand {
                    along,
                    width,
                    root,
                    tip,
                }) = strand(&Point { at, normal, ..a }, rng)
                else {
                    continue;
                };
                let across = normal.cross(along).normalize_or(Vec3::X);
                let mut corner = |at: Vec3, normal: Vec3, look: Look| {
                    shape.point(Point {
                        at,
                        normal: normal.normalize_or(Vec3::Y),
                        look,
                        hold: a.hold,
                    })
                };
                let sink = -0.015 * normal;
                let out = normal + 0.35 * Vec3::Y;
                let ridge = corner(at + normal * (0.8 * width) + along * 0.3, out, root.mix(tip, 0.4));
                let end = corner(at + along, out, tip);
                let ends =
                    [-1.0, 1.0].map(|side| corner(at + sink + across * (side * width), out + across * side, root));
                // From below one sees its dark side.
                let under = [
                    (sink - across * width, root),
                    (sink + across * width, root),
                    (along, tip.shaded(0.5)),
                ]
                .map(|(place, look)| corner(at + place, -normal, look.shaded(0.6)));
                shape.triangle([ends[0], ridge, end]);
                shape.triangle([ridge, ends[1], end]);
                shape.triangle(under);
            }
        }
    }

    /// A lump of tubes along some places, as thick as each of them says.
    fn branch(
        shape: &mut Shape,
        places: &[(Vec3, f32)],
        sides: u32,
        hold: Hold,
        look: impl Fn(Vec3, Vec3, f32) -> Look,
    ) {
        let rings: Vec<Ring> = places
            .iter()
            .map(|(at, radius)| Ring {
                at: *at,
                radius: *radius,
                hold,
            })
            .collect();
        shape.tube(&rings, sides, look);
    }

    fn bark(at: Vec3) -> Look {
        let look = Look::new([74, 52, 34], 0.95, 0.0);
        look.shaded(0.75 + 0.5 * layers(at * vec3(9.0, 3.0, 9.0), 2))
    }

    /// The troll's bones, as this part needs them.
    const HEAD: usize = 3;
    const HANDS: [usize; 2] = [7, 11];
    const FINGERS: [usize; 2] = [8, 12];
    const MUD: usize = 19;

    /// Mapinguari: red-brown fur in shags, one eye, claws, and a mouth with teeth in his belly.
    fn beast(stuff: &mut Stuff) {
        let mut rng = Rng::new(7, "fur");
        // A trunk instead of the mud in his hand.
        let hand = stuff.bind.get(MUD).map_or(Vec3::ZERO, |bone| bone.translation);
        let shape = &mut stuff.shape;
        strip(shape);
        let skin = Look::new([92, 58, 44], 0.8, 0.0);
        for point in &mut shape.points {
            // Teeth stay as they are.
            if point.look.tint.x < 0.25 {
                point.look = skin.shaded(0.55 + 0.45 * layers(point.at * 6.0, 3));
            }
        }
        let bare = shape.clone();
        let mouth = vec3(0.0, 1.27, 0.0);
        let half = vec2(0.31, 0.17);
        let eye = front(&bare, 0.0, 2.33).at;
        let across =
            |at: Vec3, edge: f32| (at - mouth).xy().length() < edge || ((at - mouth).xy() / half).length() < 1.25;
        let [root, tip] = [Look::new([46, 22, 14], 0.95, 0.0), Look::new([150, 78, 38], 0.9, 0.0)];
        grow(shape, &mut rng, 0.0050, |point, rng| {
            let Point { at, normal, hold, .. } = *point;
            let bone = usize::from(hold.bones[0]);
            let is_face = bone == HEAD && normal.z < -0.35 && at.y < 2.42 || bone == 4;
            let is_bare = FINGERS.contains(&bone) || at.y < 0.16 || (normal.z < 0.0 && at.z < -0.2 && across(at, 0.0));
            if is_face || is_bare {
                return None;
            }
            // Longest on the shoulders, the back and the forearms.
            let mane = step(1.6, 2.1, at.y) * step(-0.3, 0.2, at.z) + 0.6 * step(0.7, 1.1, at.x.abs());
            let length = rng.range(0.15, 0.24) * (1.0 + 0.9 * mane.min(1.2));
            let fall =
                Vec3::NEG_Y + normal * rng.range(0.35, 0.6) + vec3(rng.range(-0.2, 0.2), 0.0, rng.range(-0.2, 0.2));
            let shade = 0.65 + 0.6 * layers(at * 2.3, 2) + rng.range(-0.1, 0.15);
            Some(Strand {
                along: fall.normalize_or(Vec3::NEG_Y) * length,
                width: rng.range(0.045, 0.07),
                root: root.shaded(shade),
                tip: tip.shaded(shade),
            })
        });
        // The mouth: a hot throat, lips, and teeth from above and from below.
        let hold = front(&bare, mouth.x, mouth.y).hold;
        let on = |turn: f32, share: f32| {
            let (x, y) = (
                mouth.x + half.x * share * turn.cos(),
                mouth.y + half.y * share * turn.sin(),
            );
            front(&bare, x, y).at.with_x(x).with_y(y)
        };
        const PARTS: usize = 22;
        let turn = |index: usize| index as f32 / PARTS as f32 * std::f32::consts::TAU;
        let depth = (0..PARTS).map(|index| on(turn(index), 0.9).z).fold(f32::MAX, f32::min) - 0.02;
        let inside = |share: f32| Look::glowing([255, 170, 90], 0.75 - 0.6 * share);
        let point = |at: Vec3, look: Look| Point {
            at,
            normal: Vec3::NEG_Z,
            look,
            hold,
        };
        let center = shape.point(point(mouth.with_z(depth), inside(0.0)));
        let rows = [0.55, 1.0].map(|share| {
            let row: Vec<u32> = (0..PARTS)
                .map(|index| {
                    let at = on(turn(index), share);
                    let z = if share < 1.0 { depth } else { at.z.min(depth + 0.05) };
                    shape.point(point(at.with_z(z), inside(share)))
                })
                .collect();
            row
        });
        for index in 0..PARTS {
            let next = (index + 1) % PARTS;
            shape.triangle([center, rows[0][index], rows[0][next]]);
            shape.quad([rows[0][index], rows[0][next], rows[1][next], rows[1][index]]);
        }
        let lips = Look::new([104, 34, 30], 0.35, 0.0);
        let ring: Vec<(Vec3, f32)> = (0..=PARTS)
            .map(|index| {
                let at = on(turn(index), 1.04);
                (at.with_z(at.z.min(depth + 0.05) - 0.01), 0.042)
            })
            .collect();
        branch(shape, &ring, 6, hold, |at, _, _| {
            lips.shaded(0.7 + 0.5 * layers(at * 14.0, 2))
        });
        let bone = Look::new([226, 212, 176], 0.4, 0.0);
        for (side, count) in [(1.0_f32, 9_usize), (-1.0, 8)] {
            for index in 0..count {
                let share = (index as f32 + 0.5) / count as f32;
                let angle = side * std::f32::consts::PI * (0.06 + 0.88 * share);
                let from = on(angle, 0.98);
                let from = from.with_z(from.z.min(depth + 0.03) - 0.03);
                let length = 0.13 + 0.07 * (index % 3 == 1) as u8 as f32;
                let to = from + vec3(-0.12 * (from.x - mouth.x), -side * length, -0.035);
                shape.horn(from, to, 0.030, vec3(0.0, 0.0, -0.02), 5, bone, hold);
            }
        }
        // One eye, as large as a fist.
        let head = Hold::by(HEAD);
        let eye = eye.with_x(0.0) + vec3(0.0, 0.0, 0.05);
        shape.ball(eye, 0.125, 16, head, |out| {
            if out.z < -0.93 && out.x.abs() < 0.16 {
                Look::new([8, 4, 3], 0.1, 0.0)
            } else if out.z < -0.55 {
                Look::glowing([255, 190, 60], 0.95)
            } else {
                Look::new([190, 140, 110], 0.3, 0.0)
            }
        });
        let lid: Vec<(Vec3, f32)> = (0..=10)
            .map(|index| {
                let angle = std::f32::consts::PI * (0.02 + 0.96 * index as f32 / 10.0);
                (
                    eye + vec3(0.150 * angle.cos(), 0.085 * angle.sin() + 0.035, -0.075),
                    0.048,
                )
            })
            .collect();
        branch(shape, &lid, 6, head, |_, _, _| skin.shaded(0.45));
        // Claws like sickles.
        let horn = Look::new([40, 32, 28], 0.3, 0.0);
        for bone in FINGERS {
            let Some(bind) = stuff.bind.get(bone) else {
                continue;
            };
            for x in [-0.10, -0.035, 0.035, 0.10] {
                let (from, to) = (*bind * vec3(x, 0.10, 0.02), *bind * vec3(1.5 * x, 0.48, 0.15));
                shape.horn(
                    from,
                    to,
                    0.034,
                    bind.rotation * vec3(0.0, 0.05, -0.08),
                    6,
                    horn,
                    Hold::by(bone),
                );
            }
        }
        let mut trunk = Shape::default();
        let half = vec3(0.35, 2.1, 0.2);
        branch(
            &mut trunk,
            &[(-half, 0.50), (-0.3 * half, 0.44), (0.4 * half, 0.42), (half, 0.36)],
            10,
            Hold::by(0),
            |at, out, _| {
                if out.y.abs() > 0.7 {
                    Look::new([196, 158, 104], 0.8, 0.0)
                } else {
                    bark(at)
                }
            },
        );
        shape.add(&trunk, hand, 0.26, Hold::by(MUD));
        stuff.missile = Some(trunk);
        // What is left of it on the ground are splinters of bark.
        let mut litter = Shape::default();
        for index in 0..9 {
            let turn = Quat::from_rotation_y(index as f32 * 2.4);
            let at = turn * Vec3::X * (0.25 + 0.07 * index as f32);
            litter.horn(
                at,
                at + turn * vec3(0.3, 0.5, 0.45),
                0.11,
                Vec3::ZERO,
                4,
                bark(at),
                Hold::by(0),
            );
        }
        stuff.splash = Some(litter);
    }

    /// Re della Fangaia: wet mud and moss, a crown of roots with shining fungi, shelves of them on his shoulders, and a trunk as his club.
    fn king(stuff: &mut Stuff) {
        let mut rng = Rng::new(11, "crown");
        let shape = &mut stuff.shape;
        let bare = shape.clone();
        let moss = Look::new([66, 88, 34], 0.95, 0.0);
        for point in &mut shape.points {
            let Point { at, normal, look, .. } = *point;
            if look.glow > 0.0 || look.tint.element_sum() > 1.1 {
                continue;
            }
            // Mud runs down over him and shines, and moss lies on everything that looks up.
            let runs = step(0.05, 0.35, layers(at * vec3(9.0, 1.3, 9.0), 2));
            let mud = Look::new([58, 42, 28], 0.22, 0.0).mix(look.shaded(0.62), runs);
            let green = step(0.25, 0.75, normal.y + 0.5 * layers(at * 5.0, 2)) * step(1.0, 1.7, at.y);
            point.look = mud.mix(moss.shaded(0.8 + 0.5 * layers(at * 8.0, 2)), 0.9 * green);
        }
        // Beards of moss and thin roots hang from his chin, arms and belt.
        grow(shape, &mut rng, 0.016, |point, rng| {
            let Point { at, normal, look, hold } = *point;
            let bone = usize::from(hold.bones[0]);
            let is_beard = bone == 4 && normal.y < 0.3;
            let hangs = normal.y < 0.35 && at.y > 0.75 && !HANDS.contains(&bone) && !FINGERS.contains(&bone);
            let is_face = bone == HEAD && normal.z < -0.2;
            if look.glow > 0.0 || is_face || !(is_beard || hangs && rng.chance(0.75)) {
                return None;
            }
            // He raises his arms, and long strands would stand up on them like thorns.
            let is_arm = (5..=12).contains(&bone);
            if is_arm && rng.chance(0.6) {
                return None;
            }
            let length = match (is_beard, is_arm) {
                (true, _) => rng.range(0.25, 0.5),
                (_, true) => rng.range(0.07, 0.16),
                _ => rng.range(0.14, 0.36),
            };
            let tint = if rng.chance(0.6) { [84, 104, 40] } else { [82, 62, 40] };
            let look = Look::new(tint, 0.9, 0.0).shaded(rng.range(0.6, 1.1));
            Some(Strand {
                along: (Vec3::NEG_Y + normal * 0.22).normalize_or(Vec3::NEG_Y) * length,
                width: rng.range(0.022, 0.045),
                root: look.shaded(0.6),
                tip: look,
            })
        });
        let head = Hold::by(HEAD);
        let top = bare
            .points
            .iter()
            .filter(|point| usize::from(point.hold.bones[0]) == HEAD);
        let (low, high) = top.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), point| {
            (low.min(point.at), high.max(point.at))
        });
        let middle = vec3(0.0, high.y - 0.09, 0.45 * low.z + 0.55 * high.z);
        let round = |turn: f32, reach: f32| vec3(reach * turn.cos(), 0.0, 1.1 * reach * turn.sin());
        // A wreath of twisted roots, and a tall spike out of every knot.
        for (shift, thick) in [(0.0, 0.052), (2.1, 0.040)] {
            let wreath: Vec<(Vec3, f32)> = (0..=16)
                .map(|index| {
                    let turn = index as f32 / 16.0 * std::f32::consts::TAU;
                    let wave = (3.0 * turn + shift).sin();
                    (
                        middle + round(turn, 0.255 + 0.02 * wave) + Vec3::Y * (0.035 * (3.0 * turn + shift).cos()),
                        thick,
                    )
                })
                .collect();
            branch(shape, &wreath, 7, head, |at, _, _| bark(at));
        }
        const SPIKES: usize = 11;
        for index in 0..SPIKES {
            let turn = (index as f32 + 0.5) / SPIKES as f32 * std::f32::consts::TAU;
            // The tallest one stands over his brow.
            let tall = if index % 2 == 0 { 0.44 } else { 0.27 } + 0.10 * (0.5 - 0.5 * turn.sin());
            let from = middle + round(turn, 0.25);
            let to = middle + round(turn + 0.12, 0.40) + Vec3::Y * tall;
            let look = bark(from).mix(Look::new([176, 150, 104], 0.8, 0.0), 0.25);
            shape.horn(from, to, 0.052, round(turn, 0.09) - Vec3::Y * 0.02, 6, look, head);
            if index % 2 == 0 {
                let knot = from.lerp(to, 0.45) + round(turn, 0.08);
                shape.horn(
                    knot,
                    knot + round(turn + 1.3, 0.13) + Vec3::Y * 0.13,
                    0.026,
                    Vec3::ZERO,
                    5,
                    look,
                    head,
                );
            } else {
                let gem = from + round(turn, 0.035) + Vec3::Y * 0.02;
                shape.ball(gem, 0.042, 8, head, |_| Look::glowing([255, 210, 110], 0.7));
            }
        }
        // Shelf fungi on shoulders and back.
        let cap = Look::new([170, 92, 40], 0.7, 0.0);
        let rim = Look::new([226, 200, 150], 0.7, 0.0);
        let mut placed: Vec<Vec3> = Vec::new();
        for _ in 0..4_000 {
            let point = bare.points[rng.below(bare.points.len())];
            let bone = usize::from(point.hold.bones[0]);
            let is_good = (bone == 2 || bone == 5 || bone == 9)
                && point.at.y > 1.45
                && point.normal.z > -0.35
                && (-0.1..0.75).contains(&point.normal.y)
                && point.look.tint.element_sum() < 0.6
                && placed.iter().all(|other| other.distance(point.at) > 0.27);
            if !is_good {
                continue;
            }
            placed.push(point.at);
            let out = point.normal.with_y(0.0).normalize_or(Vec3::Z);
            let size = rng.range(0.13, 0.23);
            let place = Transform::from_translation(point.at + out * (0.25 * size))
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + out * 0.18).normalize()));
            let outline = [
                vec2(-0.30, 0.10),
                vec2(-0.02, 0.96),
                vec2(0.06, 1.0),
                vec2(0.20, 0.72),
                vec2(0.27, 0.02),
            ];
            let outline = outline.map(|at| at * size);
            shape.lathe(place, &outline, 14, point.hold, |at| {
                let at = place.to_matrix().inverse().transform_point3(at) / size;
                let bands = 0.5 + 0.5 * (at.xz().length() * 17.0).sin();
                if at.y < 0.0 || at.xz().length() > 0.93 {
                    rim
                } else {
                    cap.shaded(0.65 + 0.5 * bands)
                }
            });
            if placed.len() == 9 {
                break;
            }
        }
        // His club: half a trunk with the stumps of its branches.
        if let Some(bind) = stuff.bind.get(HANDS[0]).copied() {
            let hold = Hold::by(HANDS[0]);
            let along = |far: f32| bind * (GRIP + CLUB * far);
            let club = [
                (-0.24, 0.055),
                (0.0, 0.062),
                (0.35, 0.085),
                (0.75, 0.135),
                (1.02, 0.165),
                (1.14, 0.12),
            ];
            let club = club.map(|(far, radius)| (along(far), radius));
            branch(shape, &club, 10, hold, |at, out, share| {
                let green = step(0.3, 0.8, out.y + 0.6 * layers(at * 7.0, 2)) * step(0.35, 0.7, share);
                bark(at).mix(moss, 0.8 * green)
            });
            for index in 0..9 {
                let share = 0.62 + 0.055 * index as f32;
                let turn = Quat::from_axis_angle(CLUB, index as f32 * 2.4);
                let out = bind.rotation * (turn * CLUB.any_orthonormal_vector());
                let from = along(share) + out * 0.10;
                shape.horn(
                    from,
                    from + out * 0.17,
                    0.040,
                    Vec3::ZERO,
                    5,
                    bark(from).shaded(1.3),
                    hold,
                );
            }
        }
    }

    /// Where his club lies in the hand of the king, in the space of that bone, and where it points to.
    const GRIP: Vec3 = vec3(0.0, 0.17, 0.09);
    const CLUB: Vec3 = vec3(0.0, 0.707, 0.707);

    /// Colosso Disboscatore: rust, a saw around his drill, tusks to push trunks over, a row of lamps, and trunks chained to his back.
    fn harvester(stuff: &mut Stuff) {
        const HULL: usize = 1;
        const BIT: usize = 5;
        let shape = &mut stuff.shape;
        let [rust, dark, moss] = [
            Look::new([116, 48, 24], 0.95, 0.1),
            Look::new([44, 42, 42], 0.7, 0.5),
            Look::new([62, 78, 34], 0.95, 0.0),
        ];
        for point in &mut shape.points {
            let Point { at, normal, look, .. } = *point;
            if look.glow > 0.0 {
                continue;
            }
            let eaten = step(-0.15, 0.30, layers(at * 5.0, 3));
            let is_painted = look.tint.x > 3.0 * look.tint.z && look.tint.x > 0.12;
            let base = if is_painted {
                look.mix(rust, 0.35 + 0.65 * eaten)
            } else {
                look.mix(dark, 0.4).mix(rust, 0.55 * eaten)
            };
            let green = step(0.45, 0.9, normal.y + 0.4 * layers(at * 6.0, 2)) * step(1.2, 1.7, at.y);
            point.look = base.shaded(0.8).mix(moss, 0.85 * green);
        }
        let hull = Hold::by(HULL);
        let (low, high) = bounds(shape, HULL);
        let steel = Look::new([150, 146, 140], 0.35, 0.9);
        // Tusks at the lower edge of the front.
        for side in [-1.0, 1.0] {
            let from = vec3(0.24 * side, low.y + 0.20, low.z + 0.12);
            shape.horn(
                from,
                from + vec3(0.13 * side, 0.36, -0.62),
                0.075,
                vec3(0.05 * side, -0.16, -0.04),
                8,
                dark.mix(steel, 0.35),
                hull,
            );
        }
        // A row of lamps on the roof of the cabin, not on the pipes that stick out of it farther back.
        let front = shape.points.iter().filter(|point| {
            let Point { at, hold, .. } = point;
            usize::from(hold.bones[0]) == HULL && at.x.abs() < 0.36 && at.z < low.z + 0.45
        });
        let roof = front.map(|point| point.at.y).fold(low.y, f32::max);
        let bar = vec3(0.0, roof + 0.02, low.z + 0.24);
        shape.slab(
            Transform::from_translation(bar),
            vec3(0.42, 0.03, 0.035),
            0.01,
            Vec2::ONE,
            hull,
            |_| dark,
        );
        for x in [-0.34, -0.115, 0.115, 0.34] {
            let place = Transform::from_translation(bar + vec3(x, 0.085, -0.02))
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
            shape.lathe(
                place,
                &[
                    vec2(-0.08, 0.0),
                    vec2(-0.08, 0.055),
                    vec2(0.06, 0.085),
                    vec2(0.075, 0.085),
                ],
                12,
                hull,
                |_| dark,
            );
            shape.lathe(place, &[vec2(0.055, 0.080), vec2(0.075, 0.0)], 12, hull, |_| {
                Look::glowing([255, 220, 170], 0.8)
            });
        }
        // Three trunks on his back, with their pale cuts to the sides, and the chains that hold them.
        let cut = Look::new([198, 160, 104], 0.8, 0.0);
        for (index, (up, back, radius, half)) in [
            (0.16, 0.19, 0.20, 0.72),
            (0.52, 0.16, 0.17, 0.60),
            (0.34, 0.45, 0.16, 0.66),
        ]
        .into_iter()
        .enumerate()
        {
            let middle = vec3(0.03 * index as f32 - 0.03, low.y + up, high.z + back);
            let places = [-1.0, -0.98, -0.3, 0.4, 0.98, 1.0].map(|share: f32| {
                let thick = if share.abs() == 1.0 { 0.9 } else { 1.0 - 0.06 * share };
                (
                    middle + vec3(half * share, 0.02 * (share * 5.0).sin(), 0.0),
                    radius * thick,
                )
            });
            branch(shape, &places, 11, hull, |at, out, _| {
                if out.x.abs() > 0.7 {
                    cut
                } else {
                    bark(at).mix(moss, 0.7 * step(0.3, 0.9, out.y))
                }
            });
        }
        for x in [-0.30, 0.30] {
            let chain: Vec<(Vec3, f32)> = [
                (0.72, 0.02),
                (0.70, 0.34),
                (0.40, 0.64),
                (0.14, 0.44),
                (-0.04, 0.20),
                (0.02, 0.0),
            ]
            .map(|(up, back)| (vec3(x, low.y + up, high.z + back), 0.026))
            .to_vec();
            branch(shape, &chain, 6, hull, |at, _, _| {
                dark.shaded(0.7 + 0.6 * (at.y * 90.0).sin().abs())
            });
        }
        // The saw turns with the drill.
        if let Some(bind) = stuff.bind.get(BIT) {
            let hold = Hold::by(BIT);
            let place = *bind * Transform::from_xyz(0.0, 0.16, 0.0);
            let worn = |at: Vec3| steel.mix(rust, step(0.0, 0.5, layers(at * 7.0, 2)));
            shape.lathe(
                place,
                &[
                    vec2(-0.030, 0.05),
                    vec2(-0.016, 0.40),
                    vec2(0.016, 0.40),
                    vec2(0.030, 0.05),
                ],
                28,
                hold,
                worn,
            );
            for index in 0..14 {
                let turn = Quat::from_rotation_y(index as f32 / 14.0 * std::f32::consts::TAU);
                let (from, to) = (
                    place * (turn * vec3(0.385, 0.0, 0.0)),
                    place * (turn * vec3(0.50, 0.0, 0.085)),
                );
                shape.horn(
                    from,
                    to,
                    0.046,
                    place.rotation * (turn * vec3(0.02, 0.0, -0.02)),
                    4,
                    steel,
                    hold,
                );
            }
        }
    }

    /// Somebody small as a giant: the same movements in his size, slower by its root, so that they look heavy. Attacks that the small one does
    /// not know become others that he knows, at the moments that the rules say.
    pub struct Giant {
        lord: EnemyKind,
        size: f32,
        small: Box<dyn Motion>,
        /// The attack of the small one with both fists on the ground.
        slam: Option<(u8, &'static Attack)>,
        age: f32,
        /// How far he has got in his fight: his eyes shine more and more.
        fury: f32,
        /// How far he has woken up, from 0 to 1.
        awake: f32,
        /// How much of a strike was over in the picture before.
        struck: f32,
    }

    impl Giant {
        fn new(guise: &Guise) -> Self {
            let attacks = species(guise.wears).attacks.iter().enumerate();
            let mut slams = attacks.filter(|(_, attack)| matches!(attack.form, Form::Swipe { arc } if arc > 2.0));
            Self {
                lord: guise.lord,
                size: guise.size(),
                small: kinds::motion(guise.wears),
                slam: slams.next().map(|(index, attack)| (index as u8, attack)),
                age: 0.0,
                fury: 0.0,
                awake: 0.0,
                struck: 0.0,
            }
        }

        /// What the small one does instead: a mood, how much of it is over, and the attack.
        fn instead<'a>(&self, now: &Now<'a>) -> (Mood, f32, Option<(u8, &'a Attack)>) {
            let (mood, share) = (now.mood, now.share);
            let Some((index, _)) = self.slam else {
                // A machine races its engine before it breaks loose, and stands still behind its ray.
                return match (mood, now.attack) {
                    (Mood::Roar(_), _) => (Mood::Recover, share, None),
                    (Mood::Windup(_) | Mood::Strike(_), Some((_, attack)))
                        if matches!(attack.form, Form::Beam { .. }) =>
                    {
                        (Mood::Close(0), share, None)
                    }
                    _ => (mood, share, now.attack),
                };
            };
            // He throws up his arms and shows his belly.
            let roars = (Mood::Windup(index), 0.25, self.slam);
            match (mood, now.attack.map(|(_, attack)| attack.form)) {
                (Mood::Roar(_), _) => roars,
                (Mood::Windup(_) | Mood::Strike(_), Some(Form::Swipe { arc })) if arc < 1.0 => roars,
                (Mood::Windup(_), Some(Form::Leap { .. } | Form::Erupt { .. })) => {
                    (Mood::Windup(index), share, self.slam)
                }
                // The fists come down when he does.
                (Mood::Strike(_), Some(Form::Leap { .. })) => (Mood::Strike(index), 0.36 * share, self.slam),
                (Mood::Strike(_), Some(Form::Erupt { .. })) => (Mood::Strike(index), share, self.slam),
                _ => (mood, share, now.attack),
            }
        }
    }

    impl Motion for Giant {
        fn bones(&self) -> usize {
            self.small.bones()
        }

        fn pose(&mut self, now: &Now, bones: &mut [Transform]) -> Signs {
            let size = self.size;
            let slow = size.sqrt();
            let is_asleep = now.mood == Mood::Guard && now.down.is_none();
            crate::rig::ease(&mut self.awake, if is_asleep { 0.0 } else { 1.0 }, 3.0, now.delta);
            self.age += now.delta / slow * if is_asleep { 0.35 } else { 1.0 };
            if let Mood::Roar(phase) = now.mood {
                self.fury = f32::from(phase);
            }
            let (mood, share, attack) = self.instead(now);
            let small = Now {
                delta: now.delta / slow,
                age: self.age,
                place: now.place.with_translation(now.place.translation / size),
                velocity: now.velocity / slow,
                is_grounded: now.is_grounded,
                mood,
                share,
                attack,
                // A blow does not throw him about.
                hurt: 0.4 * now.hurt,
                blow: now.blow,
                // As long as nobody disturbs him he hangs his head and sleeps.
                is_stunned: now.is_stunned || is_asleep,
                down: now.down.map(|down| down / slow),
                // The hero is as small for him as the small one would be for the hero.
                prey: now.prey.map(|prey| prey / size - Vec3::Y * (1.3 - 1.3 / size)),
                solids: None,
            };
            let mut signs = self.small.pose(&small, bones);
            let strikes = matches!(now.mood, Mood::Strike(_));
            let form = now.attack.map(|(_, attack)| attack.form);
            if self.slam.is_none() {
                signs.spark = signs.spark.filter(|_| !is_asleep);
                self.stamp(now, form, bones, &mut signs);
            }
            self.struck = if strikes { now.share } else { 0.0 };
            for bone in bones.iter_mut() {
                bone.translation *= size;
                bone.scale *= size;
            }
            if self.lord == EnemyKind::ReDellaFangaia
                && let Some(hand) = bones.get(HANDS[0]).copied()
                && let Some(mud) = bones.get_mut(MUD)
            {
                // The mud that he throws hangs at the end of his club.
                mud.translation = hand * (GRIP + CLUB * 1.05);
            }
            signs.eyes *= size;
            // His steps are felt from afar.
            signs.thud = signs.thud.map(|(at, force)| (at * size, (1.9 * force).min(1.0)));
            signs.spark = signs.spark.map(|at| at * size);
            signs.glow *= (0.25 + 0.75 * self.awake) * (1.0 + 0.3 * self.fury);
            if matches!(now.mood, Mood::Roar(_)) {
                signs.glow *= 1.5;
            }
            signs
        }
    }

    impl Giant {
        /// A machine that stamps: it jumps, and comes down with all its weight when the rules say so. Before that it goes down on its knees.
        fn stamp(&mut self, now: &Now, form: Option<Form>, bones: &mut [Transform], signs: &mut Signs) {
            let is_stamp = matches!(form, Some(Form::Swipe { arc }) if arc > 2.0);
            if now.down.is_some() || now.is_stunned {
                return;
            }
            match now.mood {
                Mood::Windup(_) if is_stamp => signs.glow = 1.5 + 2.5 * now.share,
                Mood::Strike(_) if is_stamp => {
                    let share = (now.share / LANDS).min(1.0);
                    let high = 0.55 * 4.0 * share * (1.0 - share);
                    for bone in bones.iter_mut() {
                        bone.translation.y += high;
                    }
                    if self.struck < LANDS && now.share >= LANDS {
                        signs.thud = Some((now.place.translation / self.size, 1.0));
                    }
                }
                Mood::Windup(_) | Mood::Strike(_) if matches!(form, Some(Form::Beam { .. })) => {
                    signs.glow = 1.5
                        + 3.0
                            * if matches!(now.mood, Mood::Strike(_)) {
                                1.0
                            } else {
                                now.share
                            };
                }
                Mood::Roar(_) => {
                    // The engine shakes all of him.
                    let shake = 0.015 * vec3((self.age * 61.0).sin(), (self.age * 83.0).sin(), 0.0);
                    for bone in bones.iter_mut() {
                        bone.translation += shake;
                    }
                    signs.glow = 2.5 + (self.age * 40.0).sin().signum();
                }
                _ => {}
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const SCREENS: [u32; 5] = [30, 45, 60, 90, 144];

        fn dressed(guise: &Guise) -> Stuff {
            let file = format!(
                "{}/../../assets/{}",
                env!("CARGO_MANIFEST_DIR"),
                kinds::file(guise.wears)
            );
            let body = Baked::read(&std::fs::read(file).expect("bake it first")).expect("a body");
            let mut stuff = Stuff::new(&body).expect("points");
            (guise.dress)(&mut stuff);
            stuff
        }

        /// What the loading screen waits for, and what a picture of him costs next to one of the small one. Only for looking at:
        /// `cargo test -- --ignored --nocapture cost`.
        #[test]
        #[ignore = "prints a time, proves nothing"]
        fn cost_of_dressing_a_lord() {
            for guise in &GUISES {
                let clock = std::time::Instant::now();
                let mut lap = {
                    let mut last = 0.0;
                    move || {
                        let now = clock.elapsed().as_secs_f32() * 1e3;
                        now - std::mem::replace(&mut last, now)
                    }
                };
                let Stuff {
                    shape,
                    bind,
                    missile,
                    splash,
                } = dressed(guise);
                let made = lap();
                let triangles = shape.triangles.len();
                let model = Model {
                    shape,
                    grain: guise.grain,
                    bind,
                    missile,
                    splash,
                };
                let bytes = crate::body::write(&model).expect("a sound body");
                assert!(Baked::read(&bytes).is_ok());
                let packed = lap();
                let now = Now {
                    velocity: Vec3::NEG_Z * species(guise.lord).stroll,
                    ..Now::calm(Transform::default(), 0.0)
                };
                let mut poses = |motion: &mut dyn Motion| {
                    let mut bones = vec![Transform::IDENTITY; motion.bones()];
                    lap();
                    for _ in 0..10_000 {
                        std::hint::black_box(motion.pose(&now, &mut bones));
                    }
                    lap() / 10.0
                };
                let (small, giant) = (poses(&mut *kinds::motion(guise.wears)), poses(&mut Giant::new(guise)));
                println!(
                    "{:?}: {triangles} triangles, shape {made:.1} ms, packing {packed:.1} ms; a pose {giant:.2} µs, of the small one {small:.2} µs",
                    guise.lord
                );
            }
        }

        /// What a strike of his looks like at so many pictures a second: the places and forces of all thuds, and the share at which each came.
        fn thuds(guise: &Guise, index: u8, rate: u32) -> Vec<(f32, Vec3, f32)> {
            let attack = &species(guise.lord).attacks[usize::from(index)];
            let mut giant = Giant::new(guise);
            let mut bones = vec![Transform::IDENTITY; giant.bones()];
            let place = Transform::from_xyz(40.0, 3.0, -7.0);
            let delta = 1.0 / rate as f32;
            let mut thuds = Vec::new();
            for (mood, seconds) in [
                (Mood::Chase, 1.0),
                (Mood::Windup(index), attack.warning),
                (Mood::Strike(index), attack.lasts),
                (Mood::Recover, 0.5),
            ] {
                for picture in 0..(seconds / delta).ceil() as u32 {
                    let share = (picture as f32 * delta / seconds).min(1.0);
                    let is_blow = !matches!(mood, Mood::Chase | Mood::Recover);
                    let now = Now {
                        delta,
                        mood,
                        share,
                        attack: is_blow.then_some((index, attack)),
                        ..Now::calm(place, 0.0)
                    };
                    let signs = giant.pose(&now, &mut bones);
                    assert!(
                        bones
                            .iter()
                            .all(|bone| bone.is_finite() && bone.rotation.is_normalized())
                    );
                    thuds.extend(signs.thud.map(|(at, force)| (share, at, force)));
                }
            }
            thuds
        }

        #[test]
        fn a_lord_has_the_size_and_the_triangles_that_were_agreed() {
            for guise in &GUISES {
                let stuff = dressed(guise);
                let (count, size) = (stuff.shape.triangles.len(), guise.size());
                let used = stuff.shape.triangles.iter().flatten();
                let high = used
                    .map(|corner| stuff.shape.points[*corner as usize].at.y)
                    .fold(0.0, f32::max);
                println!(
                    "{:?}: {count} triangles, {:.2} m high, {size:.2} times as large",
                    guise.lord,
                    high * size
                );
                assert!((6_000..=16_000).contains(&count), "{:?}: {count}", guise.lord);
                // They stoop a little, and a crown or a row of lamps makes them higher.
                let tall = species(guise.lord).height;
                assert!(
                    (0.85 * tall..1.25 * tall).contains(&(high * size)),
                    "{:?}: {high}",
                    guise.lord
                );
                let bones = stuff.bind.len();
                let holds = stuff.shape.points.iter().map(|point| point.hold);
                assert!(
                    holds
                        .into_iter()
                        .all(|hold| hold.bones.iter().all(|bone| usize::from(*bone) < bones))
                );
                let throws = species(guise.lord)
                    .attacks
                    .iter()
                    .any(|attack| matches!(attack.form, Form::Throw { .. }));
                assert_eq!(stuff.missile.is_some(), throws, "{:?}", guise.lord);
            }
        }

        #[test]
        fn a_great_blow_shakes_the_ground_once_when_it_lands_on_every_screen() {
            for guise in &GUISES {
                for (index, attack) in species(guise.lord).attacks.iter().enumerate() {
                    let lands = match attack.form {
                        Form::Swipe { arc } if arc > 2.0 => LANDS,
                        // He comes down at the end of his leap.
                        Form::Leap { .. } => 0.92,
                        _ => continue,
                    };
                    for rate in SCREENS {
                        let thuds = thuds(guise, index as u8, rate);
                        let heavy: Vec<_> = thuds.iter().filter(|(.., force)| *force > 0.9).collect();
                        assert_eq!(heavy.len(), 1, "{:?}, attack {index} at {rate}: {thuds:?}", guise.lord);
                        let (share, at, _) = heavy[0];
                        assert!(
                            (share - lands).abs() < 0.09,
                            "{:?}, attack {index} at {rate}: {share}",
                            guise.lord
                        );
                        assert!(at.distance(vec3(40.0, 3.0, -7.0)) < 4.0, "{at}");
                    }
                }
            }
        }

        /// For which share of the time one of two feet stands still while somebody walks at this speed.
        fn stands(motion: &mut dyn Motion, feet: [usize; 2], speed: f32, rate: f32) -> f32 {
            let mut bones = vec![Transform::IDENTITY; motion.bones()];
            let mut place = Transform::from_xyz(40.0, 3.0, -7.0);
            let delta = 1.0 / rate;
            let mut last = [Vec3::ZERO; 2];
            let (mut still, mut all) = (0, 0);
            for picture in 0..(8.0 * rate) as u32 {
                place.translation.z -= speed * delta;
                let now = Now {
                    delta,
                    mood: Mood::Chase,
                    velocity: Vec3::NEG_Z * speed,
                    ..Now::calm(place, 0.0)
                };
                motion.pose(&now, &mut bones);
                let at = feet.map(|foot| place * bones[foot].translation);
                if picture as f32 > rate {
                    all += 1;
                    let slides = [0, 1].map(|index| at[index].distance(last[index]) / delta);
                    still += u32::from(slides.iter().any(|slide| *slide < 0.05 * speed));
                }
                last = at;
            }
            still as f32 / all as f32
        }

        #[test]
        fn a_giant_walks_as_firmly_as_the_small_one_on_every_screen() {
            for guise in &GUISES {
                let feet = if guise.wears == EnemyKind::TrollDiFango {
                    [15, 18]
                } else {
                    [12, 15]
                };
                let (speed, slow) = (species(guise.lord).stroll, guise.size().sqrt());
                for rate in SCREENS.map(|rate| rate as f32) {
                    let small = stands(&mut *kinds::motion(guise.wears), feet, speed / slow, rate * slow);
                    let giant = stands(&mut Giant::new(guise), feet, speed, rate);
                    println!("{:?} at {rate}: {giant:.2}, the small one {small:.2}", guise.lord);
                    assert!(
                        (giant - small).abs() < 0.03,
                        "{:?} at {rate}: {giant}, {small}",
                        guise.lord
                    );
                }
            }
        }

        #[test]
        fn he_lies_on_the_ground_after_his_fall() {
            for guise in &GUISES {
                let stuff = dressed(guise);
                let mut giant = Giant::new(guise);
                let mut bones = stuff.bind.clone();
                for picture in 0..200 {
                    let mut now = Now::calm(Transform::default(), 0.0);
                    now.mood = if picture < 60 { Mood::Chase } else { Mood::Reel };
                    now.down = (picture >= 60).then(|| ((picture - 60) as f32 / 60.0).min(1.7));
                    giant.pose(&now, &mut bones);
                }
                let moves: Vec<Mat4> = bones
                    .iter()
                    .zip(&stuff.bind)
                    .map(|(bone, bind)| bone.to_matrix() * bind.to_matrix().inverse())
                    .collect();
                let used = stuff.shape.triangles.iter().flatten();
                let mut heights: Vec<f32> = used
                    .map(|corner| {
                        let Point { at, hold, .. } = stuff.shape.points[*corner as usize];
                        let held =
                            (0..4).map(|i| hold.shares[i] * moves[usize::from(hold.bones[i])].transform_point3(at).y);
                        held.sum()
                    })
                    .collect();
                heights.sort_by(f32::total_cmp);
                let part = |share: f32| heights[(share * (heights.len() - 1) as f32) as usize];
                println!(
                    "{:?}: 2 % below {:.2} m, 98 % below {:.2} m",
                    guise.lord,
                    part(0.02),
                    part(0.98)
                );
                assert!(
                    part(0.02) > -0.45 && part(0.02) < 0.35,
                    "{:?}: {}",
                    guise.lord,
                    part(0.02)
                );
                assert!(
                    part(0.98) < 0.62 * species(guise.lord).height,
                    "{:?}: {}",
                    guise.lord,
                    part(0.98)
                );
            }
        }
    }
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
