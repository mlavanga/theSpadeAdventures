//! Everything that flies, glows and bursts.
//!
//! All of it is made of flat [sprites](sprite) that a single draw call paints: [motes](cloud) that fly by themselves, the
//! [looks] of every burst, whatever [lasts](lasting) as long as a condition, a blow or a shot, and the [end](awakening) of the game.
//!
//! The player always has to see hero and enemies. So light around a body belongs behind it ([`Canvas::behind`]), and dust stays low.

mod awakening;
mod cloud;
mod draw;
mod lasting;
mod looks;
mod sprite;

use bevy::prelude::*;
use ts_arsenal::{Look, Spell, power};
use ts_contracts::{
    Act, AppState, Body, Burst, Conditions, Dash, Deed, Detail, Effect, Hero, Loading, MainCamera, Phase, Realm, Shake,
    ShowSet,
};

use super::shots::{Ropes, Shots};
use draw::Drawn;
use lasting::Shown;
use looks::Show;
use sprite::{Canvas, Ink, Shape};

/// Looks of weapons that no other part has to know about.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) enum Flourish {
    /// Lightning between two places.
    Spark { from: Vec3, to: Vec3 },
    /// A shot leaves.
    Muzzle { at: Vec3, look: Look, charge: f32 },
    /// A shot has flown this way.
    Trail {
        from: Vec3,
        to: Vec3,
        look: Look,
        charge: f32,
    },
    /// The blow after the leap of the jaguar lands.
    Claws { at: Vec3 },
    /// A shot ends in the wood or in the ground.
    Stuck { at: Vec3, along: Vec3, look: Look },
    /// Something heavy comes down on the ground.
    Slam { at: Vec3 },
}

/// Name of this part for [`Loading`].
const PART: &str = "effects";

pub(crate) fn build(app: &mut App) {
    app.add_message::<Flourish>()
        .init_resource::<Canvas>()
        .init_resource::<Show>();
    if !draw::build(app) {
        // Tests without a graphics card.
        return;
    }
    app.world_mut().resource_mut::<Loading>().report(PART, 0.0);
    app.add_systems(OnExit(AppState::InGame), |mut show: ResMut<Show>| show.clear())
        .add_systems(
            Update,
            (
                show_all.in_set(ShowSet::Effects),
                show_specimens
                    .in_set(ShowSet::Effects)
                    .after(show_all)
                    .run_if(in_state(AppState::Loading)),
            ),
        );
}

/// One of each shape in front of the camera, until the graphics card has drawn them. The loading screen covers them.
fn show_specimens(
    time: Res<Time<Real>>,
    drawn: Res<Drawn>,
    cameras: Query<&Transform, With<MainCamera>>,
    mut canvas: ResMut<Canvas>,
    mut loading: ResMut<Loading>,
    mut frames: Local<u32>,
    mut waited: Local<f32>,
) {
    /// Without a camera or a shader there is nothing to wait for.
    const PATIENCE: f32 = 20.0;
    const ENOUGH: u32 = 5;
    if *frames >= ENOUGH {
        return;
    }
    if let Ok(eye) = cameras.single() {
        for (i, shape) in Shape::ALL.into_iter().enumerate() {
            let aside = i as f32 - 0.5 * (Shape::ALL.len() - 1) as f32;
            let at = eye.translation + eye.forward() * 4.0 + eye.right() * 0.2 * aside;
            canvas.facing(
                shape,
                at,
                Vec2::splat(0.1),
                0.0,
                0.3,
                0.5,
                Ink {
                    light: Vec3::ONE,
                    cover: 0.5,
                },
            );
        }
    }
    *waited += time.delta_secs();
    *frames += u32::from(drawn.get());
    if *waited > PATIENCE {
        *frames = ENOUGH;
    }
    loading.report(PART, *frames as f32 / ENOUGH as f32);
}

/// Whether a hero is casting the leap of the jaguar. A dodge and a step towards an enemy are dashes as well, and `ts_contracts::Effect` has
/// no value for the leap yet that `ts_powers` could write.
fn leaps(hero: &Hero, act: &Act) -> bool {
    matches!(act.deed, Some(Deed::Cast(slot)) if matches!(power(hero.power(slot)).form, Spell::Leap { .. }))
}

type Bodies<'a> = (
    Entity,
    &'a Transform,
    &'a Body,
    &'a Conditions,
    &'a Act,
    Option<&'a Hero>,
);

fn show_all(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    phase: Option<Res<State<Phase>>>,
    detail: Res<Detail>,
    realm: Option<Res<Realm>>,
    shots: Res<Shots>,
    ropes: Res<Ropes>,
    cameras: Query<&Transform, (With<MainCamera>, Without<Body>)>,
    bodies: Query<Bodies>,
    mut bursts: MessageReader<Burst>,
    mut flourishes: MessageReader<Flourish>,
    mut dashes: MessageReader<Dash>,
    mut shakes: MessageWriter<Shake>,
    mut canvas: ResMut<Canvas>,
    mut show: ResMut<Show>,
) {
    let Ok(eye) = cameras.single() else {
        canvas.sprites.clear();
        return;
    };
    let (canvas, show, realm) = (&mut *canvas, &mut *show, realm.as_deref());
    let is_paused = phase.is_some_and(|phase| *phase.get() == Phase::Paused);
    let step = if is_paused { 0.0 } else { time.delta_secs() };
    canvas.begin(eye, step);
    // Fewer small things on weak machines, but not less than the player has to see.
    show.amount = detail.reach.clamp(0.5, 1.4);
    show.flow = 1.0;

    let hero = bodies.iter().find(|(.., hero)| hero.is_some());
    for burst in bursts.read() {
        let is_near = |(who, place, ..): (Entity, &Transform, &Body, &Conditions, &Act, Option<&Hero>)| {
            (place.translation.distance(burst.at) < 1.5).then_some(who)
        };
        show.burst(*burst, hero.and_then(is_near), realm);
        let strength = match burst.effect {
            Effect::Shockwave => 0.65,
            Effect::Pulse | Effect::Serpent => 0.3,
            _ => continue,
        };
        // Whoever stands far away feels less of it.
        let near = 1.0 - (burst.at.distance(eye.translation) / 40.0).min(1.0);
        shakes.write(Shake(strength * near));
    }
    for flourish in flourishes.read() {
        show.flourish(*flourish, realm);
    }
    let middle = |body: &Body, place: &Transform| place.translation + Vec3::Y * 0.5 * body.mover.shape.height;
    let place = |entity| bodies.get(entity).ok().map(|(_, place, body, ..)| middle(body, place));
    for dash in dashes.read() {
        if let Some((who, place, body, _, act, Some(hero))) = hero
            && leaps(hero, act)
        {
            show.leap(who, middle(body, place), dash.way, eye.translation, realm);
        }
    }
    show.flow = (60.0 * step).min(3.0);
    show.go_on(step, canvas, realm, place);
    for (_, place, body, conditions, act, hero) in &bodies {
        let shape = body.mover.shape;
        let shown = Shown {
            place,
            radius: shape.radius,
            height: shape.height,
            velocity: body.mover.velocity,
            conditions,
        };
        lasting::conditions(shown, show, canvas, realm);
        if let Some(hero) = hero {
            lasting::deed(shown, hero, act, show, canvas, realm);
        }
    }
    for shot in &shots.0 {
        lasting::shot(shot, fixed.overstep_fraction(), place(shot.by), show, canvas);
    }
    for rope in &ropes.0 {
        if let (Some(from), Some(to)) = (place(rope.by), place(rope.to)) {
            lasting::rope(from, to, canvas);
            lasting::dragged(to, show, realm);
        }
    }
    canvas.sort();
}

#[cfg(test)]
mod tests {
    use ts_core::{HeroId, PowerId};

    use super::*;

    #[test]
    fn only_the_leap_of_the_jaguar_looks_like_one() {
        let mut leaping = Vec::new();
        for id in HeroId::ALL {
            let hero = Hero { id: *id, held: 0 };
            let mut act = Act::default();
            assert!(!leaps(&hero, &act));
            for deed in [Deed::Dodge, Deed::Attack(0), Deed::Windup] {
                act.begin(deed, 0.3);
                assert!(!leaps(&hero, &act), "{deed:?}");
            }
            for slot in 0..2 {
                act.begin(Deed::Cast(slot), 0.3);
                if leaps(&hero, &act) {
                    leaping.push(hero.power(slot));
                }
            }
        }
        assert_eq!(leaping, [PowerId::BalzoDelGiaguaro]);
    }
}
