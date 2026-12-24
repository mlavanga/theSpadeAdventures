//! Draws flat shapes into pixels with smooth edges.

use bevy::math::Vec2;

/// Points are given in a square of 24 x 24 with y down.
type Points = &'static [(f32, f32)];

#[derive(Clone, Copy)]
pub enum Shape {
    /// Centre and radius
    Disc((f32, f32), f32),
    /// Centre, radius and width
    Ring((f32, f32), f32, f32),
    /// A line through all points, and its width
    Line(Points, f32),
    /// A curve with two handles, and its width
    Curve([(f32, f32); 4], f32),
    /// A filled polygon
    Area(Points),
}

/// One stroke of the brush.
#[derive(Clone, Copy)]
pub enum Stroke {
    Add(Shape),
    /// Takes away what is there, a little more than the shape by the second number.
    Cut(Shape, f32),
    /// Adds the shape, and then its mirror image from left to right.
    Twice(Shape),
}

const CURVE_PIECES: usize = 14;

/// How much of the point is covered, from 0 to 1. `sharpness` is the number of pixels per unit, and everything that is added gets wider by
/// `rim` units on all sides.
pub fn coverage(strokes: &[Stroke], at: Vec2, sharpness: f32, rim: f32) -> f32 {
    let ink = |distance: f32| (0.5 - distance * sharpness).clamp(0.0, 1.0);
    let mirrored = Vec2::new(24.0 - at.x, at.y);
    strokes.iter().fold(0.0, |before: f32, stroke| match stroke {
        Stroke::Add(shape) => before.max(ink(distance(shape, at) - rim)),
        Stroke::Cut(shape, more) => before.min(1.0 - ink(distance(shape, at) - more)),
        Stroke::Twice(shape) => before.max(ink(distance(shape, at).min(distance(shape, mirrored)) - rim)),
    })
}

/// Distance from the edge of the shape, negative inside.
fn distance(shape: &Shape, at: Vec2) -> f32 {
    match *shape {
        Shape::Disc(center, radius) => at.distance(center.into()) - radius,
        Shape::Ring(center, radius, width) => (at.distance(center.into()) - radius).abs() - 0.5 * width,
        Shape::Line(points, width) => {
            let pieces = points
                .windows(2)
                .map(|pair| to_piece(at, pair[0].into(), pair[1].into()));
            pieces.fold(f32::MAX, f32::min) - 0.5 * width
        }
        Shape::Curve(points, width) => {
            let [a, b, c, d] = points.map(Vec2::from);
            let mut nearest = f32::MAX;
            let mut last = a;
            for piece in 1..=CURVE_PIECES {
                let t = piece as f32 / CURVE_PIECES as f32;
                let (ab, bc, cd) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
                let next = ab.lerp(bc, t).lerp(bc.lerp(cd, t), t);
                nearest = nearest.min(to_piece(at, last, next));
                last = next;
            }
            nearest - 0.5 * width
        }
        Shape::Area(points) => {
            let mut nearest = f32::MAX;
            let mut is_inside = false;
            for (index, point) in points.iter().enumerate() {
                let (a, b) = (Vec2::from(*point), Vec2::from(points[(index + 1) % points.len()]));
                nearest = nearest.min(to_piece(at, a, b));
                if (a.y > at.y) != (b.y > at.y) && at.x < (b.x - a.x) * (at.y - a.y) / (b.y - a.y) + a.x {
                    is_inside = !is_inside;
                }
            }
            if is_inside { -nearest } else { nearest }
        }
    }
}

fn to_piece(at: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = b - a;
    let share = ((at - a).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
    at.distance(a + along * share)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_cover_what_is_inside() {
        let square = Shape::Area(&[(4.0, 4.0), (20.0, 4.0), (20.0, 20.0), (4.0, 20.0)]);
        let covered = |strokes: &[Stroke], x: f32, y: f32| coverage(strokes, Vec2::new(x, y), 4.0, 0.0);
        assert_eq!(covered(&[Stroke::Add(square)], 12.0, 12.0), 1.0);
        assert_eq!(covered(&[Stroke::Add(square)], 2.0, 12.0), 0.0);
        assert_eq!(covered(&[Stroke::Add(square)], 4.0, 12.0), 0.5);
        let rimmed = |x: f32| coverage(&[Stroke::Add(square)], Vec2::new(x, 12.0), 4.0, 2.0);
        assert_eq!((rimmed(3.0), rimmed(2.0), rimmed(1.0)), (1.0, 0.5, 0.0));
        let hole = [Stroke::Add(square), Stroke::Cut(Shape::Disc((12.0, 12.0), 3.0), 0.0)];
        assert_eq!((covered(&hole, 12.0, 12.0), covered(&hole, 17.0, 12.0)), (0.0, 1.0));
        let twice = [Stroke::Twice(Shape::Disc((4.0, 12.0), 2.0))];
        assert_eq!((covered(&twice, 4.0, 12.0), covered(&twice, 20.0, 12.0)), (1.0, 1.0));
    }
}
