//! A flat place without a window where a hero meets enemies that stand still. Used by the tests of the powers as well.

use std::collections::VecDeque;

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_collision::{Mover, Shape};
use ts_contracts::{
    Act, AppState, Body, Burst, Conditions, ContractsPlugin, Dash, Deed, Defeat, Enemy, Energy, Figure, Game, Hero,
    Intent, Life, PlaySound, Recharge, SimSet, Sound, Strike, Way, Wound,
};
use ts_core::{Difficulty, EnemyKind, HeroId, Progress};

pub struct Arena {
    pub app: App,
    pub hero: Entity,
}

/// What the player does in the next steps, and what it holds down after that.
#[derive(Resource, Default)]
struct Script {
    steps: VecDeque<Intent>,
    held: Intent,
}

/// Everything that was told since the last look.
#[derive(Resource, Default)]
pub struct Diary {
    pub wounds: Vec<Wound>,
    pub defeats: Vec<Defeat>,
    pub sounds: Vec<Sound>,
    pub dashes: Vec<Dash>,
    pub bursts: Vec<Burst>,
    /// Deeds of the hero that have begun.
    pub deeds: Vec<Deed>,
}

/// Strikes the hero every time it is its turn, like the enemies of `ts_enemies`: not while it is stunned.
#[derive(Component)]
pub struct Bully {
    pub damage: f32,
    pub turns: u32,
}

/// Can be pushed about like the enemies of `ts_enemies`: a share of every push moves it, and fades within a moment.
#[derive(Component)]
pub struct Loose {
    pub weight: f32,
    pub push: Vec3,
}

impl Arena {
    pub fn new(plugins: impl FnOnce(&mut App), id: HeroId, difficulty: Difficulty) -> Self {
        let mut app = App::new();
        app.add_plugins((TimePlugin, StatesPlugin, ContractsPlugin))
            .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
            .insert_resource(Game(Progress::new(id, difficulty, 1)))
            .init_resource::<Script>()
            .init_resource::<Diary>()
            .add_systems(FixedPreUpdate, play)
            .add_systems(
                FixedUpdate,
                ((rush, drift).in_set(SimSet::Movement), bully.in_set(SimSet::Attack)),
            )
            .add_systems(FixedPostUpdate, write_diary);
        plugins(&mut app);
        app.finish();
        app.cleanup();
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        let life = ts_rules::full_life(id, 1);
        let energy = ts_rules::full_energy(id, 1);
        let hero = (
            Body::new(Shape::HERO, Vec3::ZERO, 0.0),
            Hero { id, held: 0 },
            Figure { hero: id, held: 0 },
            Life { now: life, full: life },
            Energy {
                now: energy,
                full: energy,
            },
            Recharge::default(),
            Way::Free,
        );
        let hero = app.world_mut().spawn(hero).id();
        let mut arena = Self { app, hero };
        arena.on_ground(arena.hero);
        arena
    }

    fn on_ground(&mut self, who: Entity) {
        let ground = ts_collision::Ground {
            normal: Vec3::Y,
            capsule: None,
        };
        self.get_mut::<Body>(who).mover.ground = Some(ground);
    }

    /// Somebody with an average life who stands at a place.
    pub fn enemy(&mut self, kind: EnemyKind, at: Vec3) -> Entity {
        let life = ts_rules::average_enemy();
        let shape = Shape {
            radius: 0.5,
            height: 1.4,
            ..Shape::HERO
        };
        let enemy = (
            Enemy { kind },
            Body::new(shape, at, 0.0),
            Life { now: life, full: life },
        );
        self.app.world_mut().spawn(enemy).id()
    }

    pub fn now(&self) -> f32 {
        self.app.world().resource::<Time<Fixed>>().elapsed_secs()
    }

    /// Goes on for some seconds of the game, however slowly it runs.
    pub fn play(&mut self, seconds: f32) {
        self.play_until(seconds, |_| false);
    }

    /// Goes on until something has happened, and says after how many seconds of the game it has.
    pub fn play_until(&mut self, longest: f32, mut has_happened: impl FnMut(&mut Self) -> bool) -> Option<f32> {
        let begin = self.now();
        while self.now() - begin < longest - 1e-4 {
            self.app.update();
            if has_happened(self) {
                return Some(self.now() - begin);
            }
        }
        None
    }

    /// The keys go down in the next step, and are up again after it.
    pub fn press(&mut self, intent: Intent) {
        self.script().steps.push_back(intent);
    }

    pub fn hold(&mut self, intent: Intent) {
        self.script().held = intent;
    }

    fn script(&mut self) -> Mut<'_, Script> {
        self.app.world_mut().resource_mut::<Script>()
    }

    pub fn diary(&mut self) -> Mut<'_, Diary> {
        self.app.world_mut().resource_mut::<Diary>()
    }

    pub fn get<T: Component>(&self, who: Entity) -> &T {
        self.app.world().get::<T>(who).expect("it has this component")
    }

    pub fn get_mut<T: Component<Mutability = bevy::ecs::component::Mutable>>(&mut self, who: Entity) -> Mut<'_, T> {
        self.app.world_mut().get_mut::<T>(who).expect("it has this component")
    }

    pub fn lost(&self, who: Entity) -> f32 {
        let life = self.get::<Life>(who);
        life.full - life.now
    }

    pub fn conditions(&self, who: Entity) -> Conditions {
        *self.get::<Conditions>(who)
    }

    pub fn write(&mut self, strike: Strike) {
        self.app.world_mut().write_message(strike);
    }
}

fn play(mut script: ResMut<Script>, mut intent: ResMut<Intent>) {
    *intent = script.steps.pop_front().unwrap_or(script.held);
}

/// Stands in for `ts_player`: rushes the hero.
fn rush(
    time: Res<Time>,
    mut dashes: MessageReader<Dash>,
    mut rest: Local<(Vec3, f32)>,
    mut heroes: Query<&mut Body, With<Hero>>,
) {
    if let Some(dash) = dashes.read().last() {
        *rest = (dash.way / dash.seconds, dash.seconds);
    }
    let step = time.delta_secs().min(rest.1);
    rest.1 -= step;
    for mut body in &mut heroes {
        let Mover { feet, .. } = &mut body.mover;
        *feet += rest.0 * step;
    }
}

/// Stands in for `ts_enemies`.
fn bully(
    mut bullies: Query<(Entity, &mut Bully, &Life, &Conditions)>,
    heroes: Query<(Entity, &Body), With<Hero>>,
    mut strikes: MessageWriter<Strike>,
) {
    let Ok((hero, body)) = heroes.single() else { return };
    for (enemy, mut bully, life, conditions) in &mut bullies {
        if life.now > 0.0 && conditions.pace() > 0.0 {
            bully.turns += 1;
            if bully.turns % 30 == 1 {
                strikes.write(blow(enemy, hero, bully.damage, body.mover.center()));
            }
        }
    }
}

/// Stands in for `ts_enemies`: whoever is pushed slides over the level ground.
fn drift(time: Res<Time>, mut wounds: MessageReader<Wound>, mut pushed: Query<(&mut Loose, &mut Body)>) {
    /// Share of a push that is left after a second.
    const LEFT: f32 = 0.004;
    for Wound { strike, .. } in wounds.read() {
        if let Ok((mut loose, _)) = pushed.get_mut(strike.to) {
            assert!(strike.push.y < 1.5, "a strong push upwards would make it jump");
            let weight = loose.weight;
            loose.push += strike.push * weight;
        }
    }
    for (mut loose, mut body) in &mut pushed {
        let velocity = loose.push.with_y(0.0);
        loose.push *= LEFT.powf(time.delta_secs());
        body.mover.velocity = velocity;
        body.mover.feet += velocity * time.delta_secs();
    }
}

pub fn blow(by: Entity, to: Entity, damage: f32, at: Vec3) -> Strike {
    Strike {
        to,
        by: Some(by),
        damage,
        harm: ts_contracts::Harm::Mud,
        at,
        push: Vec3::ZERO,
        stun: 0.0,
    }
}

fn write_diary(
    mut diary: ResMut<Diary>,
    mut wounds: MessageReader<Wound>,
    mut defeats: MessageReader<Defeat>,
    mut sounds: MessageReader<PlaySound>,
    mut dashes: MessageReader<Dash>,
    mut bursts: MessageReader<Burst>,
    heroes: Query<&Act, With<Hero>>,
) {
    diary.wounds.extend(wounds.read());
    diary.defeats.extend(defeats.read());
    diary.sounds.extend(sounds.read().map(|play| play.sound));
    diary.dashes.extend(dashes.read());
    diary.bursts.extend(bursts.read());
    let begun = heroes
        .iter()
        .filter(|act| act.seconds == 0.0)
        .filter_map(|act| act.deed);
    diary.deeds.extend(begun);
}
