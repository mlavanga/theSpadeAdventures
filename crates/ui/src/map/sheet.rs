//! The sheet of paper and the brush: flat shapes with soft edges, painted into pixels one over the other.

use bevy::math::Vec2;

use super::style::Paint;

pub struct Sheet {
    pub side: usize,
    /// Red, green, blue and how much of the paper is there.
    pub pixels: Vec<u8>,
    /// How often the brush has looked how far away an edge is, once for every edge and pixel. This is what painting costs, whatever else the
    /// computer has to do meanwhile.
    pub looks: usize,
}

impl Sheet {
    pub fn new(side: usize) -> Self {
        Self {
            side,
            pixels: vec![0; 4 * side * side],
            looks: 0,
        }
    }

    pub fn set(&mut self, (x, y): (usize, usize), (red, green, blue): Paint, alpha: f32) {
        let first = 4 * (y * self.side + x);
        self.pixels[first..first + 4].copy_from_slice(&[red, green, blue, 255.0 * alpha].map(|value| value as u8));
    }

    /// Lays colour over the pixels between two corners, as much of it at every point as `cover` says, from 0 to 1. For this it looks at so many
    /// edges.
    pub fn lay(&mut self, [low, high]: [Vec2; 2], edges: usize, color: Paint, cover: impl Fn(Vec2) -> f32) {
        self.paint([low, high], edges, |at| (color, cover(at)));
    }

    /// The same with a colour that changes from point to point.
    pub fn paint(&mut self, [low, high]: [Vec2; 2], edges: usize, paint: impl Fn(Vec2) -> (Paint, f32)) {
        let most = Vec2::splat(self.side as f32 - 1.0);
        if high.cmplt(Vec2::ZERO).any() || low.cmpgt(most).any() {
            return;
        }
        let (low, high) = (low.floor().max(Vec2::ZERO), high.ceil().min(most));
        let size = high - low + 1.0;
        self.looks += edges * (size.x * size.y) as usize;
        for y in low.y as usize..=high.y as usize {
            for x in low.x as usize..=high.x as usize {
                let ((red, green, blue), cover) = paint(Vec2::new(x as f32, y as f32) + 0.5);
                if cover <= 0.0 {
                    continue;
                }
                let first = 4 * (y * self.side + x);
                for (pixel, value) in self.pixels[first..first + 3].iter_mut().zip([red, green, blue]) {
                    let before = f32::from(*pixel);
                    *pixel = (before + (value - before) * cover.min(1.0) + 0.5) as u8;
                }
            }
        }
    }

    /// A line of the pen through these points.
    pub fn stroke(&mut self, points: &[Vec2], width: f32, color: Paint, alpha: f32) {
        self.lay(bounds(points, 0.5 * width + 1.0), points.len() - 1, color, |at| {
            alpha * ink(to_line(at, points) - 0.5 * width)
        });
    }

    /// Fills what lies between these corners.
    pub fn area(&mut self, corners: &[Vec2], color: Paint, alpha: f32) {
        self.lay(bounds(corners, 1.0), corners.len(), color, |at| {
            alpha * ink(to_area(at, corners))
        });
    }

    pub fn disc(&mut self, center: Vec2, radius: f32, color: Paint, alpha: f32) {
        let reach = Vec2::splat(radius + 1.0);
        self.lay([center - reach, center + reach], 1, color, |at| {
            alpha * ink(at.distance(center) - radius)
        });
    }
}

/// How much a pixel is covered by something whose edge is so far away, negative inside of it.
pub fn ink(distance: f32) -> f32 {
    (0.5 - distance).clamp(0.0, 1.0)
}

fn bounds(points: &[Vec2], more: f32) -> [Vec2; 2] {
    let low = points.iter().copied().fold(Vec2::MAX, Vec2::min);
    let high = points.iter().copied().fold(Vec2::MIN, Vec2::max);
    [low - more, high + more]
}

/// Distance to the line through these points.
fn to_line(at: Vec2, points: &[Vec2]) -> f32 {
    let pieces = points.windows(2).map(|ends| to_piece(at, ends[0], ends[1]));
    pieces.fold(f32::MAX, f32::min)
}

pub fn to_piece(at: Vec2, from: Vec2, to: Vec2) -> f32 {
    let along = to - from;
    let share = (at - from).dot(along) / along.length_squared().max(1e-6);
    at.distance(from + along * share.clamp(0.0, 1.0))
}

/// Distance to the edge of a polygon, negative inside.
fn to_area(at: Vec2, corners: &[Vec2]) -> f32 {
    let mut nearest = f32::MAX;
    let mut is_inside = false;
    for (index, a) in corners.iter().enumerate() {
        let b = corners[(index + 1) % corners.len()];
        nearest = nearest.min(to_piece(at, *a, b));
        if (a.y > at.y) != (b.y > at.y) && at.x < (b.x - a.x) * (at.y - a.y) / (b.y - a.y) + a.x {
            is_inside = !is_inside;
        }
    }
    if is_inside { -nearest } else { nearest }
}
