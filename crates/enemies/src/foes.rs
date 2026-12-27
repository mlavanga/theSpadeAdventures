//! The enemies as bodies in the game: they think, move, strike, suffer and fall.

use bevy::prelude::*;
use ts_ai::{Brain, Field, Harm as Nature, Mood, Neighbour, Plan, Scene, Turns, is_at_altar, species};
use ts_collision::{Nearby, STEP_SECONDS, Solids};
use ts_contracts::{
    Act, AppState, Body, Burst, Conditions, Deed, Defeat, Effect, Enemy, Harm, Hero, Hunted, Life, PlaySound, Realm,
    Respawn, Shake, SimSet, Sound, Strike, Wound,
};
use ts_core::EnemyKind;
use ts_rules::Trial;

use crate::shots;

/// How long the defeated lie on the ground, and how long they take to dissolve.
pub const LIES: f32 = 2.0;
pub const DISSOLVES: f32 = 0.9;
/// A lord lies there for so long. His fall is over at the first of these times, and what is left of [`LIES`] then takes until the second one.
const SETTLED: f32 = 1.7;
const LORD_LIES: f32 = 4.0;
const STAGGERS: f32 = 0.45;
/// Companions within this distance hear an alarm, in metres.
const CALL: f32 = 16.0;
/// Whoever is this many metres above the ground, on a platform or a vine, is out of reach for everybody who is as far below him.
pub const ABOVE: f32 = 5.0;
/// Share of a push that is left after a second.
const PUSH_LEFT: f32 = 0.004;
/// Armour is put on anew in every step. `ts_combat` counts it down once before it looks, so it holds for one step and not for a second one.
pub const ARMOUR: f32 = 1.5 * STEP_SECONDS;
/// Water splashes under whoever has at least so much of it around his feet, in metres, and again after so many seconds of walking.
const WET: f32 = 0.05;
const TREADS: f32 = 0.45;

/// Why somebody is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    /// For the hero. He knows where he is.
    Hunts,
    /// The same, but because the lord of an arena has called him. He leaves with the lord.
    Helps,
    /// For an ancient seed: the number of his duty in `encounters().guards`. He stays around the place where he appears.
    Guards(usize),
    /// As the lord of an arena with this middle. He waits there until somebody wakes him up.
    Reigns(Vec3),
}

/// An enemy of the running game. What everybody else has to know about it is in `Enemy`, `Body`, `Life`, `Act` and `Conditions`.
#[derive(Component)]
pub struct Foe {
    pub kind: EnemyKind,
    pub id: u32,
    pub brain: Brain,
    /// What it does in this step.
    pub plan: Plan,
    /// The attack with which it has struck last, and the same if it has met nobody and left it open.
    struck: u8,
    pub missed: Option<u8>,
    /// The difficulty when it appeared, and what the level of the hero made of its life and its blows then (`Trial::strength`).
    trial: &'static Trial,
    strength: f32,
    /// Velocity from blows. It fades.
    push: Vec3,
    /// 1 right after a blow, then fading, and the direction of the blow.
    pub hurt: f32,
    pub blow: Vec3,
    /// Seconds since its defeat.
    pub down: Option<f32>,
    pub role: Role,
    /// For how long the hero has been too far away.
    pub lost: f32,
    /// Seconds until the next splash as long as it is in the water, or `None` on dry ground.
    wades: Option<f32>,
}

/// What the enemies share.
#[derive(Resource, Default)]
pub struct Arena {
    pub field: Field,
    pub nearby: Nearby,
    pub turns: Turns,
    others: Vec<Neighbour>,
    next: u32,
}

impl Foe {
    pub fn is_down(&self) -> bool {
        self.down.is_some()
    }

    /// It is stunned and has lost what it was about to do. A short shock only makes it stop in the middle of a warning or a strike.
    pub fn is_dazed(&self, conditions: &Conditions) -> bool {
        let goes_on = matches!(self.brain.mood(), Mood::Windup(_) | Mood::Strike(_));
        conditions.stunned > 0.0 && !goes_on && !self.is_down()
    }
}

impl Foe {
    /// The water that it throws up: where it gets into it, and then under its steps.
    fn splash(&mut self, body: &Body, solids: &Solids) -> Option<Burst> {
        let (feet, velocity) = (body.mover.feet, body.mover.velocity);
        let Some(level) = solids.water(feet.x, feet.z).filter(|level| feet.y < level - WET) else {
            self.wades = None;
            return None;
        };
        let is_new = self.wades.is_none();
        let left = self.wades.get_or_insert(0.0);
        *left -= STEP_SECONDS;
        if *left > 0.0 || !(is_new || velocity.with_y(0.0).length() > 0.5) {
            return None;
        }
        *left = TREADS;
        Some(Burst {
            effect: Effect::Splash,
            at: feet.with_y(level),
            toward: velocity,
        })
    }

    /// Goes down without a blow, because the one whom it helped has fallen or has gone home. Nobody has beaten it.
    pub fn collapse(&mut self, commands: &mut Commands, own: Entity, act: &mut Act, turns: &mut Turns) {
        self.down = Some(0.0);
        turns.give_back(self.id);
        act.begin(Deed::Down, LIES);
        // From now on nobody aims at it, and it does not count any more.
        commands.entity(own).remove::<Enemy>();
    }

    /// Seconds of its fall in a picture that is drawn so many seconds after the last step of the rules. `shown` are those of the picture before.
    pub fn falls(&self, since: f32, shown: f32) -> Option<f32> {
        self.down.map(|down| falling(self.kind, down, since, shown))
    }
}

/// Seconds of a fall that pass within `seconds`. A lord lies there longer than the others before he dissolves.
fn passes(kind: EnemyKind, down: f32, seconds: f32) -> f32 {
    if kind.is_boss() && down >= SETTLED {
        seconds * (LIES - SETTLED) / (LORD_LIES - SETTLED)
    } else {
        seconds
    }
}

/// Never back: after a defeat and in a conversation the rules stand still, but the clock between two of their steps does not. Whoever is falling
/// just then would tremble, and hit the ground again and again.
fn falling(kind: EnemyKind, down: f32, since: f32, shown: f32) -> f32 {
    (down + passes(kind, down, since)).max(shown)
}

/// The deed that others see is the warning or the strike of the brain, with everything that holds it up. It ends when the brain has
/// given it up. Staggering and falling come from blows, not from here.
fn show(brain: &Brain, act: &mut Act) {
    let deed = match brain.mood() {
        Mood::Windup(_) => Some(Deed::Windup),
        Mood::Strike(index) => Some(Deed::Attack(index)),
        _ => None,
    };
    if deed.is_some() {
        let lasts = brain.lasts();
        *act = Act {
            deed,
            seconds: brain.share() * lasts,
            lasts,
        };
    } else if matches!(act.deed, Some(Deed::Windup | Deed::Attack(_))) {
        act.deed = None;
    }
}

/// Puts an enemy into the forest. It grows with the level of the hero.
pub fn appear(
    commands: &mut Commands,
    arena: &mut Arena,
    (kind, seed): (EnemyKind, u64),
    (trial, level): (&'static Trial, u32),
    feet: Vec3,
    look: Vec3,
    role: Role,
) -> Entity {
    let species = species(kind);
    let id = arena.next;
    arena.next += 1;
    let post = match role {
        Role::Hunts | Role::Helps => None,
        Role::Guards(_) => Some(feet),
        Role::Reigns(middle) => Some(middle),
    };
    let mut brain = Brain::new(kind, id, seed, post);
    if post.is_none() {
        brain.alarm(feet + look);
    }
    let strength = trial.strength(level);
    let full = (species.life * trial.enemy_life * strength).round();
    let mut body = Body::new(species.shape(), feet, 0.0);
    body.turn_to(look, std::f32::consts::PI);
    let foe = Foe {
        kind,
        id,
        brain,
        plan: Plan::default(),
        struck: 0,
        missed: None,
        trial,
        strength,
        push: Vec3::ZERO,
        hurt: 0.0,
        blow: Vec3::ZERO,
        down: None,
        role,
        lost: 0.0,
        wades: None,
    };
    let life = Life { now: full, full };
    commands
        .spawn((Enemy { kind }, life, body, foe, DespawnOnExit(AppState::InGame)))
        .id()
}

pub fn build(app: &mut App) {
    app.init_resource::<Arena>()
        .add_systems(OnEnter(AppState::InGame), |mut arena: ResMut<Arena>| {
            arena.turns = Turns::default()
        })
        .add_systems(
            FixedUpdate,
            (
                think.in_set(SimSet::Intent),
                go.in_set(SimSet::Movement),
                strike.in_set(SimSet::Attack),
                (suffer, fall).chain().in_set(SimSet::Outcome),
            ),
        )
        .add_systems(PostUpdate, clear.run_if(on_message::<Respawn>));
}

/// The hero, as long as he can be fought.
type Prey<'w, 's> = Query<'w, 's, (Entity, &'static Body, &'static Life), (With<Hero>, Without<Foe>)>;

fn think(
    mut arena: ResMut<Arena>,
    realm: Res<Realm>,
    heroes: Prey,
    mut foes: Query<(&mut Foe, &Body, &mut Conditions, &Life, &mut Act)>,
    mut sounds: MessageWriter<PlaySound>,
    mut hunted: ResMut<Hunted>,
) {
    let arena = &mut *arena;
    if realm.is_changed() {
        arena.field.forget();
    }
    arena.field.step();
    arena.turns.step();
    arena.others.clear();
    arena.others.extend(
        foes.iter()
            .filter(|(foe, ..)| !foe.is_down())
            .map(|(foe, body, ..)| Neighbour::new(foe.id, &body.mover)),
    );
    let prey = heroes
        .iter()
        .find(|(_, _, life)| life.now > 0.0)
        .map(|(_, body, _)| body);
    let gaze = prey.map_or(Vec3::NEG_Z, Body::forward);
    let prey = prey.map(|body| &body.mover);
    let is_at_altar = prey.is_some_and(|prey| is_at_altar(prey.feet, &realm.places.altars));
    let is_up = prey.is_some_and(|prey| prey.feet.y - realm.solids.ground(prey.feet.x, prey.feet.z) > ABOVE);
    let mut call = None;
    let mut nearest = f32::INFINITY;
    for (mut foe, body, mut conditions, life, mut act) in &mut foes {
        if foe.is_down() {
            foe.plan = Plan::default();
            continue;
        }
        let scene = Scene {
            solids: &realm.solids,
            body: &body.mover,
            yaw: body.yaw,
            prey,
            is_at_altar,
            gaze,
            others: &arena.others,
            life: life.now / life.full.max(1.0),
            pace: conditions.pace(),
            is_distracted: conditions.distracted > 0.0,
            trial: foe.trial,
        };
        foe.plan = foe
            .brain
            .step(&scene, &mut arena.field, &mut arena.nearby, &mut arena.turns);
        if let Some((Mood::Strike(index), _)) = foe.plan.begins {
            (foe.struck, foe.missed) = (index, None);
        }
        if foe.plan.opens > 0.0 {
            foe.missed = Some(foe.struck);
        }
        if foe.plan.opens > conditions.exposed {
            // It has missed: from now on every blow counts double, and the player sees the azure star.
            conditions.exposed = foe.plan.opens;
        }
        if foe.brain.is_guarded() && conditions.exposed <= 0.0 {
            conditions.guarded = conditions.guarded.max(ARMOUR);
        }
        if foe.plan.notices {
            call = Some(body.mover.feet);
        }
        if let Some(prey) = prey.filter(|_| foe.brain.is_alert()) {
            // A spider on the ground shoots at a hero on a platform, but it does not keep him from travelling on.
            let is_far_below = is_up && prey.feet.y - body.mover.feet.y > ABOVE;
            if !is_far_below {
                nearest = nearest.min(body.mover.feet.distance(prey.feet));
            }
        }
        show(&foe.brain, &mut act);
        if foe.plan.notices || matches!(foe.plan.begins, Some((Mood::Windup(_), _))) {
            sounds.write(PlaySound {
                sound: Sound::Voice(foe.kind),
                at: Some(body.mover.head()),
            });
        }
    }
    hunted.0 = nearest.is_finite().then_some(nearest);
    if let (Some(at), Some(prey)) = (call, prey) {
        alarm(&mut foes.iter_mut().map(|(foe, body, ..)| (foe, body)), at, prey.feet);
    }
}

/// Everybody nearby learns where the hero is, except a lord who waits: only who comes to him or strikes him wakes him up.
fn alarm<'a>(foes: &mut dyn Iterator<Item = (Mut<'a, Foe>, &'a Body)>, at: Vec3, prey: Vec3) {
    for (mut foe, body) in foes {
        let is_deaf = foe.is_down() || foe.brain.is_alert() || matches!(foe.role, Role::Reigns(_));
        if !is_deaf && body.mover.feet.distance(at) < CALL {
            foe.brain.alarm(prey);
        }
    }
}

fn go(
    mut arena: ResMut<Arena>,
    realm: Res<Realm>,
    mut foes: Query<(&mut Foe, &mut Body, &Conditions)>,
    mut bursts: MessageWriter<Burst>,
) {
    let nearby = &mut arena.nearby;
    for (mut foe, mut body, conditions) in &mut foes {
        let foe = &mut *foe;
        let species = species(foe.kind);
        body.turn_to(foe.plan.look, foe.plan.turn);
        let push = foe.push;
        foe.push *= PUSH_LEFT.powf(STEP_SECONDS);
        if foe.push.length_squared() < 0.01 {
            foe.push = Vec3::ZERO;
        }
        if let Some(leap) = foe.plan.leap.take() {
            body.mover.launch(leap);
        }
        if species.flies() && !foe.is_down() {
            let mut wish = foe.plan.wish + push;
            let feet = body.mover.feet;
            let height = feet.y - realm.solids.ground(feet.x, feet.z);
            if conditions.stunned > 0.0 {
                // Its motors fail, but it does not crash.
                wish.y -= (1.2 * (height - 0.35)).clamp(0.0, 2.2);
            }
            // Not into the ground, not even in a dive.
            wish.y = wish.y.max((0.25 - height) * 6.0);
            body.mover.fly(&realm.solids, nearby, wish);
        } else {
            if push.y > 1.5 && body.mover.ground.is_some() {
                let velocity = body.mover.velocity + push;
                body.mover.launch(velocity);
                foe.push = Vec3::ZERO;
            }
            let wish = (foe.plan.wish + push).with_y(0.0);
            body.mover.walk(&realm.solids, nearby, wish);
            bursts.write_batch(foe.splash(&body, &realm.solids));
        }
    }
}

pub fn harm(nature: Nature) -> Harm {
    match nature {
        Nature::Blade => Harm::Blade,
        Nature::Blunt => Harm::Blunt,
        Nature::Venom => Harm::Venom,
        Nature::Mud => Harm::Mud,
        Nature::Spark => Harm::Spark,
        Nature::Thorn => Harm::Thorn,
    }
}

fn strike(
    mut commands: Commands,
    mut foes: Query<(Entity, &mut Foe)>,
    mut heroes: Query<(Entity, &mut Conditions), (With<Hero>, Without<Foe>)>,
    mut strikes: MessageWriter<Strike>,
) {
    for (entity, mut foe) in &mut foes {
        let kind = foe.kind;
        if let Some(blow) = foe.plan.blow.take()
            && let Ok((hero, mut conditions)) = heroes.single_mut()
        {
            let attack = &species(kind).attacks[usize::from(blow.attack)];
            if is_untouchable(&conditions) {
                foe.brain.dodged();
            }
            strikes.write(Strike {
                to: hero,
                by: Some(entity),
                damage: attack.damage * foe.strength,
                harm: harm(attack.harm),
                at: blow.at,
                push: blow.push,
                stun: attack.stun,
            });
            slow(&mut conditions, attack.slow);
        }
        if let Some(throw) = foe.plan.throw.take() {
            shots::leave(&mut commands, entity, (kind, foe.strength), throw);
        }
    }
}

/// Whether a blow of this step goes past him. `ts_combat` counts down before it looks.
fn is_untouchable(conditions: &Conditions) -> bool {
    conditions.untouchable > STEP_SECONDS
}

/// Slows the hero, unless nothing can hurt him.
pub fn slow(conditions: &mut Conditions, seconds: f32) {
    if !is_untouchable(conditions) {
        conditions.slowed = conditions.slowed.max(seconds);
    }
}

/// Blows push, interrupt and alarm. The last one brings an enemy down.
pub fn suffer(
    mut commands: Commands,
    mut arena: ResMut<Arena>,
    mut wounds: MessageReader<Wound>,
    mut defeats: MessageReader<Defeat>,
    heroes: Prey,
    mut foes: Query<(&mut Foe, &Body, &mut Act)>,
) {
    let prey = heroes.iter().next().map(|(_, body, _)| body.mover.feet);
    for wound in wounds.read() {
        let strike = &wound.strike;
        let Ok((mut foe, body, mut act)) = foes.get_mut(strike.to) else {
            continue;
        };
        let species = species(foe.kind);
        // A hook only pulls and a wave only pushes: that is no pain.
        if wound.lost > 0.0 {
            let away = prey.map_or(Vec3::ZERO, |prey| body.mover.feet - prey);
            foe.hurt = 1.0;
            foe.blow = strike
                .push
                .with_y(0.0)
                .try_normalize()
                .unwrap_or(away.with_y(0.0).normalize_or(Vec3::Z));
        }
        foe.push += strike.push * species.weight;
        let at = body.mover.feet;
        if foe.is_down() {
            continue;
        }
        if wound.lost >= species.poise * foe.strength {
            foe.brain.stagger(STAGGERS, &mut arena.turns);
            // Whoever comes out of the ground, roars or lies open does not.
            if foe.brain.mood() == Mood::Reel {
                act.begin(Deed::Stagger, STAGGERS);
            }
        } else if wound.lost > 0.0 {
            foe.brain.flinch();
        }
        if let Some(prey) = prey {
            foe.brain.alarm(prey);
            alarm(&mut foes.iter_mut().map(|(foe, body, ..)| (foe, body)), at, prey);
        }
    }
    for defeat in defeats.read() {
        if let Ok((mut foe, _, mut act)) = foes.get_mut(defeat.who)
            && !foe.is_down()
        {
            foe.collapse(&mut commands, defeat.who, &mut act, &mut arena.turns);
        }
    }
}

/// Lets blows fade, and takes the defeated away.
pub fn fall(mut commands: Commands, mut foes: Query<(Entity, &mut Foe, &Body)>, mut bursts: MessageWriter<Burst>) {
    for (entity, mut foe, body) in &mut foes {
        foe.hurt = (foe.hurt - 3.5 * STEP_SECONDS).max(0.0);
        let Some(before) = foe.down else {
            continue;
        };
        let down = if before < LIES {
            before + passes(foe.kind, before, STEP_SECONDS)
        } else {
            before + STEP_SECONDS
        };
        foe.down = Some(down);
        if before < LIES && down >= LIES {
            bursts.write(Burst {
                effect: Effect::Vanish,
                at: body.mover.feet + Vec3::Y * 0.4,
                toward: Vec3::Y * body.mover.shape.height,
            });
        }
        if down >= LIES + DISSOLVES {
            commands.entity(entity).despawn();
        }
    }
}

/// A heavy step, a fist on the ground, a body that falls.
pub fn thud(
    (at, force): (Vec3, f32),
    hero: Option<Vec3>,
    bursts: &mut MessageWriter<Burst>,
    shakes: &mut MessageWriter<Shake>,
    sounds: &mut MessageWriter<PlaySound>,
) {
    bursts.write(Burst {
        effect: Effect::Dust,
        at,
        toward: Vec3::Y * force.clamp(0.2, 1.0),
    });
    let near = hero.map_or(0.0, |hero| 1.0 - (hero.distance(at) / 22.0).min(1.0));
    if near * force > 0.03 {
        shakes.write(Shake(near * force));
    }
    if force >= 0.3 {
        sounds.write(PlaySound {
            sound: Sound::Land,
            at: Some(at),
        });
    }
}

/// The hero goes on from an altar: every enemy is gone.
fn clear(mut commands: Commands, mut arena: ResMut<Arena>, foes: Query<Entity, With<Foe>>) {
    arena.turns = Turns::default();
    for foe in &foes {
        commands.entity(foe).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_falls_goes_on_falling_and_rests_with_the_rules() {
        for kind in [EnemyKind::TrollDiFango, EnemyKind::ReDellaFangaia] {
            // The rules stop after so many steps: early, right before a body hits the ground, and when it lies there.
            for steps in [3, 39, 40, 41, 200] {
                let (mut down, mut shown, mut done, mut moved) = (0.0, 0.0, 0, 0);
                // 144 pictures per second.
                for picture in 1..=144 * 5 {
                    let clock = picture as f32 / 144.0;
                    let passed = (clock / STEP_SECONDS) as u32;
                    while done < passed.min(steps) {
                        down += passes(kind, down, STEP_SECONDS);
                        done += 1;
                    }
                    let since = clock - passed as f32 * STEP_SECONDS;
                    let now = falling(kind, down, since, shown);
                    assert!(now >= shown, "{kind:?} falls back from {shown} to {now}");
                    if passed > steps + 2 && now != shown {
                        moved += 1;
                    }
                    assert!(
                        now - down <= STEP_SECONDS + 1e-4,
                        "{kind:?} is ahead of the rules: {now}, {down}"
                    );
                    shown = now;
                }
                assert!(moved <= 4, "{kind:?} trembles after {steps} steps, in {moved} pictures");
            }
        }
    }
}
