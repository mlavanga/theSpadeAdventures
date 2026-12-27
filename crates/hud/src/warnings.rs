//! A yellow star for every blow that is announced where nobody sees it: at the edge of the picture if the enemy is beside or behind it, and on
//! the trunk that hides him. In plain view he has a star of his own (`ts_enemies`).

use bevy::prelude::*;
use ts_collision::Nearby;
use ts_contracts::{Act, Body, Deed, Enemy, Hero, Life, Realm};

use crate::brush::Brush;
use crate::compass::{POINTER, Room, aside};
use crate::eye::Eye;
use crate::look::{Symbol, symbol};

/// The yellow of the star in the forest.
const YELLOW: Color = Color::srgb(1.0, 0.82, 0.24);
/// More than three nobody can heed. The nearest ones count.
const STARS: usize = 3;
/// Its size, larger than the red arrow, behind which it stands when both mean the same enemy.
const SIZE: f32 = 66.0;
/// Pixels from the edge at which the star in the forest is only half in the picture.
const EDGE: f32 = 14.0;
/// Height of the eyes, compared to that of the body.
const EYES: f32 = 0.8;
/// It grows like the one in the forest and flares up when it is time to dodge: shares of the warning.
const GROWS: f32 = 0.2;
const FLARES: f32 = 0.72;

#[derive(Resource)]
pub struct Warnings([Entity; STARS]);

pub fn hang(commands: &mut Commands, root: Entity) {
    let stars = std::array::from_fn(|_| {
        let node = Node {
            position_type: PositionType::Absolute,
            left: px(-0.5 * SIZE),
            // Around the middle of the arrow, which stands on its tip.
            top: px(-0.5 * (SIZE + POINTER)),
            width: px(SIZE),
            height: px(SIZE),
            ..default()
        };
        commands
            .spawn((
                symbol(Symbol::Star, SIZE, YELLOW),
                UiTransform::IDENTITY,
                Visibility::Hidden,
                ChildOf(root),
            ))
            .insert(node)
            .id()
    });
    commands.insert_resource(Warnings(stars));
}

/// Whether the player sees the star of an enemy whose eyes are here.
pub fn is_seen(eyes: Vec3, eye: &Eye, realm: Option<&Realm>, nearby: &mut Nearby) -> bool {
    let (Some(screen), Some((way, _))) = (eye.screen(), eye.way(eyes)) else {
        return true;
    };
    let shown = Rect::from_corners(Vec2::ZERO, screen).inflate(-EDGE);
    let is_inside = eye.see(eyes).is_some_and(|at| shown.contains(at));
    is_inside && realm.is_none_or(|realm| realm.solids.cast(nearby, eyes - way, 0.96 * way, 0.05).is_none())
}

pub fn eyes(soles: Vec3, body: &Body) -> Vec3 {
    soles + Vec3::Y * EYES * body.mover.shape.height
}

pub fn show(
    warnings: Res<Warnings>,
    realm: Option<Res<Realm>>,
    room: Room,
    eye: Eye,
    heroes: Query<&Transform, (With<Hero>, Without<Enemy>)>,
    enemies: Query<(&Act, &Life, &Body, &Transform), With<Enemy>>,
    mut brush: Brush,
    mut nearby: Local<Nearby>,
) {
    let mut nearest = [None::<(f32, Vec2, f32)>; STARS];
    if let (Some(hero), Some(screen)) = (heroes.iter().next(), eye.screen()) {
        let warn =
            |(act, life, ..): &(&Act, &Life, &Body, &Transform)| act.deed == Some(Deed::Windup) && life.now > 0.0;
        for (act, _, body, place) in enemies.iter().filter(warn) {
            let eyes = eyes(place.translation, body);
            if is_seen(eyes, &eye, realm.as_deref(), &mut nearby) {
                continue;
            }
            let Some((way, forward)) = eye.way(eyes) else { continue };
            let at = room.hold(eye.see(eyes), aside(way, forward), screen);
            let mut next = Some((place.translation.distance_squared(hero.translation), at, act.share()));
            for known in &mut nearest {
                let is_nearer = |other: (f32, Vec2, f32)| next.is_some_and(|next| next.0 < other.0);
                if known.is_none_or(is_nearer) {
                    std::mem::swap(known, &mut next);
                }
            }
        }
    }
    for (star, warning) in warnings.0.into_iter().zip(nearest) {
        brush.show(star, warning.is_some());
        if let Some((_, at, share)) = warning {
            brush.shift(star, at.x, at.y);
            brush.grow(star, large(share));
        }
    }
}

/// How large the star is after this share of the warning.
fn large(share: f32) -> f32 {
    let flare = ((share - FLARES) / (1.0 - FLARES)).clamp(0.0, 1.0);
    0.62 * (share / GROWS).clamp(0.25, 1.0) + 0.38 * flare.sqrt()
}

#[cfg(test)]
impl Warnings {
    pub fn stars(&self) -> [Entity; STARS] {
        self.0
    }
}
