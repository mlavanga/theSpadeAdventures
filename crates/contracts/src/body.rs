//! Bodies of heroes and enemies: where they are in the simulation, and how that is shown between two steps.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use ts_collision::{Mover, Shape, graze};
use ts_traversal::{Soles, tuning};

use crate::battle::Conditions;
use crate::flow::{Phase, SimSet};
use crate::player::Hero;

/// Whoever moves by the rules of the game. `ts_player` moves the hero and `ts_enemies` the enemies, both only in
/// [`SimSet::Movement`].
///
/// The `Transform` follows smoothly by itself, with its origin at the soles and looking along −Z. Nobody else writes it: turn
/// or shift the model in a child entity.
#[derive(Component, Clone, Debug)]
#[require(Transform, Visibility, Conditions, Act)]
pub struct Body {
    pub mover: Mover,
    /// Radians around the vertical axis, counted anticlockwise from −Z.
    pub yaw: f32,
    /// How far the soles are below the lowest point of the capsule, which touches a slope beside it.
    sink: f32,
    /// How it is shown on its way over roots and stones, onto which the mover gets within one step. `ts_player` takes more care of
    /// the hero and does this itself.
    glide: Soles,
    before: Before,
}

/// What the previous step has left.
#[derive(Clone, Copy, Debug, Default)]
struct Before {
    /// As it was shown
    soles: Vec3,
    yaw: f32,
    feet: Vec3,
    is_on_ground: bool,
}

/// Fastest change of the sink in metres per step. The ground below changes its slope from one step to the next.
const SINK_SPEED: f32 = 0.01;

impl Body {
    pub fn new(shape: Shape, feet: Vec3, yaw: f32) -> Self {
        Self {
            mover: Mover::at(shape, feet),
            yaw,
            sink: 0.0,
            glide: Soles::default(),
            before: Before {
                soles: feet,
                yaw,
                feet,
                is_on_ground: false,
            },
        }
    }

    /// Horizontal direction in which the body looks.
    pub fn forward(&self) -> Vec3 {
        heading(self.yaw)
    }

    /// Puts the body somewhere else at once, without a visible flight there.
    pub fn teleport(&mut self, feet: Vec3, yaw: f32) {
        *self = Self::new(self.mover.shape, feet, yaw);
    }

    /// Turns towards a direction by at most `most` radians. Its height does not matter, and no direction changes nothing.
    pub fn turn_to(&mut self, direction: Vec3, most: f32) {
        if direction.x != 0.0 || direction.z != 0.0 {
            self.yaw = wrap(self.yaw + wrap(yaw_of(direction) - self.yaw).clamp(-most, most));
        }
    }

    fn soles(&self) -> Vec3 {
        self.mover.feet + Vec3::Y * (self.glide.above() - self.sink)
    }

    /// Distance between the soles on the ground and the lowest point of the capsule.
    fn wanted_sink(&self) -> f32 {
        let Shape { radius, skin, .. } = self.mover.shape;
        self.mover
            .ground
            .map_or(0.0, |ground| (radius + skin) / ground.normal.y - radius)
    }
}

/// The body that the pointer shows, and its distance: the nearest one that the ray meets or passes closely. Solids in between
/// do not matter here. The player and the fights use the same rule, so a click means the same to both.
pub fn pick<'a>(ray: Ray3d, bodies: impl IntoIterator<Item = (Entity, &'a Body)>) -> Option<(Entity, f32)> {
    /// Farthest body that can be picked, and how much larger than itself it counts, in metres.
    const REACH: f32 = 80.0;
    const MARGIN: f32 = 0.3;
    let met = bodies.into_iter().filter_map(|(entity, body)| {
        let share = graze(
            body.mover.core(),
            body.mover.shape.radius + MARGIN,
            ray.origin,
            ray.direction * REACH,
        )?;
        Some((entity, share * REACH))
    });
    met.min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Horizontal direction of a yaw. It does not have to repeat bit by bit: nothing in the simulation adds it up over time.
pub(crate) fn heading(yaw: f32) -> Vec3 {
    Vec3::new(-libm::sinf(yaw), 0.0, -libm::cosf(yaw))
}

/// Yaw of a direction, from −π to π.
pub(crate) fn yaw_of(direction: Vec3) -> f32 {
    libm::atan2f(-direction.x, -direction.z)
}

/// The same angle between −π and π.
fn wrap(angle: f32) -> f32 {
    let turned = (angle + PI) % TAU;
    if turned < 0.0 { turned + PI } else { turned - PI }
}

/// A single deed of a body, for its animation. How it runs, falls or swings follows from [`Body`] and [`Way`](crate::Way).
/// Written by whoever decides the deed: `ts_combat`, `ts_powers`, `ts_player` for its dodge, `ts_enemies` for its enemies.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Act {
    pub deed: Option<Deed>,
    /// Seconds since it began, counted here. The deed ends by itself after `lasts`.
    pub seconds: f32,
    pub lasts: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    /// Gets ready to strike. An enemy warns the player with it. The hero draws the bow: [`Act::share`] is the charge, and it
    /// stays just short of its end while Enter is held.
    Windup,
    /// Strikes with what is in hand. The number counts the blows of a combination from 0.
    Attack(u8),
    /// Casts the first or second power: 0 or 1.
    Cast(u8),
    Dodge,
    Stagger,
    /// Lies on the ground, defeated.
    Down,
}

impl Act {
    /// Share of an attack or a cast at which the blow lands, the shot leaves or the power breaks loose. The rules and the
    /// animation both keep to it.
    pub const LANDS: f32 = 0.35;

    pub fn begin(&mut self, deed: Deed, lasts: f32) {
        *self = Self {
            deed: Some(deed),
            seconds: 0.0,
            lasts,
        };
    }

    /// How much of the deed is done, from 0 to 1.
    pub fn share(&self) -> f32 {
        if self.lasts > 0.0 {
            (self.seconds / self.lasts).min(1.0)
        } else {
            1.0
        }
    }
}

pub(crate) fn build(app: &mut App) {
    // While somebody talks everything stands still. Without this it would be shown between the last two steps over and over again.
    app.add_systems(
        FixedFirst,
        remember.run_if(in_state(Phase::Running).or_else(in_state(Phase::Talking))),
    )
    .add_systems(
        FixedUpdate,
        (sink, glide).after(SimSet::Movement).run_if(in_state(Phase::Running)),
    )
    // The defeated hero still falls down while everything else stands still.
    .add_systems(FixedUpdate, continue_deeds.before(SimSet::Intent).run_if(is_not_paused))
    .add_systems(
        RunFixedMainLoop,
        show.in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
    );
}

fn is_not_paused(phase: Option<Res<State<Phase>>>) -> bool {
    phase.is_some_and(|phase| *phase.get() != Phase::Paused)
}

fn remember(mut bodies: Query<&mut Body>) {
    for mut body in &mut bodies {
        body.before = Before {
            soles: body.soles(),
            yaw: body.yaw,
            feet: body.mover.feet,
            is_on_ground: body.mover.ground.is_some(),
        };
    }
}

fn continue_deeds(time: Res<Time>, mut acts: Query<&mut Act>) {
    for mut act in &mut acts {
        if act.deed.is_some() {
            act.seconds += time.delta_secs();
            if act.seconds >= act.lasts && act.deed != Some(Deed::Down) {
                act.deed = None;
            }
        }
    }
}

fn sink(mut bodies: Query<&mut Body>) {
    for mut body in &mut bodies {
        body.sink += (body.wanted_sink() - body.sink).clamp(-SINK_SPEED, SINK_SPEED);
    }
}

fn glide(mut bodies: Query<&mut Body, Without<Hero>>) {
    let glide = &tuning().run.glide;
    for mut body in &mut bodies {
        let mut soles = body.glide;
        if body.before.is_on_ground && body.mover.ground.is_some() {
            // What lies ahead and beside is looked up only for the hero: nobody watches the feet of an enemy that closely.
            let rose = body.mover.feet.y - body.before.feet.y;
            soles.step(rose, body.mover.velocity.y, 0.0, f32::INFINITY, glide);
        } else {
            soles.fly(glide);
        }
        body.glide = soles;
    }
}

/// Shows every body between its last two places, because frames and steps do not line up.
fn show(fixed: Res<Time<Fixed>>, mut bodies: Query<(&Body, &mut Transform)>) {
    let share = fixed.overstep_fraction();
    for (body, mut transform) in &mut bodies {
        let before = &body.before;
        transform.translation = before.soles.lerp(body.soles(), share);
        transform.rotation = Quat::from_rotation_y(before.yaw + wrap(body.yaw - before.yaw) * share);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaw_and_direction_belong_together() {
        for yaw in [-3.0, -1.5, 0.0, 0.4, 2.0, 3.1] {
            assert!((yaw_of(heading(yaw)) - yaw).abs() < 1e-5);
            assert!(heading(yaw).distance(Quat::from_rotation_y(yaw) * Vec3::NEG_Z) < 1e-5);
        }
    }

    #[test]
    fn the_pointer_picks_the_nearest_body_on_its_way() {
        let bodies = [(1, 4.0, 0.0), (2, 9.0, 0.0), (3, 2.0, 3.0)].map(|(id, ahead, aside)| {
            (
                Entity::from_raw_u32(id),
                Body::new(Shape::HERO, Vec3::new(aside, 0.0, -ahead), 0.0),
            )
        });
        let bodies = bodies
            .iter()
            .filter_map(|(entity, body)| entity.map(|entity| (entity, body)));
        let ray = Ray3d::new(Vec3::Y * 1.2, Dir3::NEG_Z);
        let (picked, distance) = pick(ray, bodies.clone()).expect("two bodies are on the way");
        assert_eq!(Some(picked), Entity::from_raw_u32(1));
        assert!((distance - 4.0).abs() < 0.01);
        assert!(
            pick(Ray3d::new(Vec3::Y * 1.2, Dir3::Z), bodies).is_none(),
            "nobody is behind"
        );
    }

    #[test]
    fn a_body_turns_the_short_way() {
        let mut body = Body::new(Shape::HERO, Vec3::ZERO, 3.0);
        body.turn_to(heading(-3.0), 0.1);
        assert!((body.yaw - 3.1).abs() < 1e-5, "{}", body.yaw);
        body.turn_to(heading(-3.0), 1.0);
        assert!((body.yaw + 3.0).abs() < 1e-5, "{}", body.yaw);
        body.turn_to(Vec3::Y, 1.0);
        assert!((body.yaw + 3.0).abs() < 1e-5, "straight up is no direction");
    }

    #[test]
    fn an_enemy_glides_over_a_root_and_the_hero_is_left_alone() {
        let mut app = App::new();
        app.add_systems(Update, (remember, walk, sink, glide).chain());
        /// Over level ground and a root of 0.25 m, onto which the mover gets within one step.
        fn walk(mut bodies: Query<&mut Body>) {
            for mut body in &mut bodies {
                let x = body.mover.feet.x + 0.05;
                body.mover.feet = Vec3::new(x, if (1.0..1.6).contains(&x) { 0.25 } else { 0.0 }, 0.0);
                body.mover.ground = Some(ts_collision::Ground {
                    normal: Vec3::Y,
                    capsule: None,
                });
            }
        }
        let enemy = app.world_mut().spawn(Body::new(Shape::HERO, Vec3::ZERO, 0.0)).id();
        let hero = Hero {
            id: ts_core::HeroId::Ambra,
            held: 0,
        };
        let hero = app
            .world_mut()
            .spawn((Body::new(Shape::HERO, Vec3::ZERO, 0.0), hero))
            .id();
        let (mut last, mut quickest, mut highest) = (None, 0.0_f32, 0.0_f32);
        for _ in 0..80 {
            app.update();
            let height = |who| {
                app.world()
                    .get::<Body>(who)
                    .map_or(f32::NAN, |body| body.soles().y + body.sink)
            };
            let shown = height(enemy);
            quickest = quickest.max((shown - last.unwrap_or(shown)).abs());
            (last, highest) = (Some(shown), highest.max(shown));
            assert_eq!(app.world().get::<Body>(hero).map(|body| body.glide.above()), Some(0.0));
        }
        assert!(quickest < 0.08, "the enemy jumps by {quickest} m");
        assert!((0.12..0.4).contains(&highest), "it rises to {highest} m");
        assert!(
            last.is_some_and(|height| height.abs() < 0.01),
            "it ends {last:?} m above the ground"
        );
    }

    #[test]
    fn a_deed_ends_by_itself_and_a_defeat_does_not() {
        let mut app = App::new();
        app.add_plugins(bevy::time::TimePlugin)
            .insert_resource(bevy::time::TimeUpdateStrategy::FixedTimesteps(1));
        app.add_systems(FixedUpdate, continue_deeds);
        let [swing, down] = [Deed::Attack(1), Deed::Down].map(|deed| {
            let mut act = Act::default();
            act.begin(deed, 0.1);
            app.world_mut().spawn(act).id()
        });
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(app.world().get::<Act>(swing).map(|act| act.deed), Some(None));
        assert_eq!(app.world().get::<Act>(down).map(|act| act.deed), Some(Some(Deed::Down)));
    }
}
