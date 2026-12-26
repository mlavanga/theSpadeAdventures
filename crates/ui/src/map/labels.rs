//! Where signs and names find room on the map. A sign always covers the point that it stands for. A name is nearer to its own place than to any
//! other one, or a thin line ties it to its place.

use std::f32::consts::TAU;

use bevy::math::{Rect, Vec2, vec2};

/// A round sign for a point of the sheet.
#[derive(Clone, Copy, Debug)]
pub struct Badge {
    pub place: Vec2,
    pub radius: f32,
    /// How far its middle may be away from its point.
    pub leeway: f32,
}

impl Badge {
    /// It stands exactly on its point.
    pub fn fixed(place: Vec2, radius: f32) -> Self {
        Self {
            place,
            radius,
            leeway: 0.0,
        }
    }

    /// It makes room for others, but its point stays under it, so many pixels away from its edge.
    pub fn loose(place: Vec2, radius: f32) -> Self {
        const RIM: f32 = 3.0;
        Self {
            place,
            radius,
            leeway: (radius - RIM).max(0.0),
        }
    }
}

/// The middles of these signs. Those that cover each other move apart as far as they may.
pub fn spread(badges: &[Badge]) -> Vec<Vec2> {
    const ROUNDS: usize = 24;
    let mut middles: Vec<Vec2> = badges.iter().map(|badge| badge.place).collect();
    for _ in 0..ROUNDS {
        for (other, b) in badges.iter().enumerate() {
            for (one, a) in badges[..other].iter().enumerate() {
                let leeway = a.leeway + b.leeway;
                let way = middles[other] - middles[one];
                let missing = a.radius + b.radius + 1.0 - way.length();
                if leeway <= 0.0 || missing <= 0.0 {
                    continue;
                }
                // Two on the very same point part in any direction, as long as it is not the one of the next pair.
                let way = way
                    .try_normalize()
                    .unwrap_or_else(|| Vec2::from_angle(0.6 + 0.382 * TAU * other as f32));
                for (index, badge, share) in [(one, a, -a.leeway / leeway), (other, b, b.leeway / leeway)] {
                    let aside = middles[index] + way * missing * share - badge.place;
                    middles[index] = badge.place + aside.clamp_length_max(badge.leeway);
                }
            }
        }
    }
    middles
}

/// A name that is to be written.
#[derive(Clone, Debug)]
pub struct Name {
    /// Where its place is.
    pub place: Vec2,
    /// Middle and radius of the sign that shows the place.
    pub at: Vec2,
    pub sign: f32,
    /// Its room in one line, and in two if it is long enough: see [`rooms_for`].
    pub sizes: Vec<Vec2>,
    /// Only for a zone, whose name is written right across it: how far away from its middle that may be.
    pub across: Option<f32>,
}

impl Name {
    /// Everything that it can ever cover.
    fn reach(&self) -> Rect {
        let size = self.sizes.iter().copied().fold(Vec2::ZERO, Vec2::max);
        let aside = self
            .across
            .map_or(size + self.sign + FAR[FAR.len() - 1], |most| 0.5 * size + most);
        Rect {
            min: self.at - aside,
            max: self.at + aside,
        }
    }
}

/// Where a name is written.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub rect: Rect,
    /// In so many lines
    pub lines: usize,
    /// The line to its place, wherever that would not be clear without it.
    pub tie: Option<[Vec2; 2]>,
    /// Around both of them
    whole: Rect,
    cost: f32,
}

/// What lies on a sheet with sides of so many pixels. Nothing is written on the torn edge.
pub struct Room {
    side: f32,
    edge: f32,
    /// What no name covers.
    taken: Vec<Rect>,
    /// What had better stay visible.
    spared: Vec<Rect>,
    /// The points that a name can be taken for, each with the index of the name that belongs to it.
    marks: Vec<(Vec2, Option<usize>)>,
}

/// Room between two names, or between a name and a sign.
const GAP: f32 = 2.0;
/// The distances between a name and the sign of its place that are tried.
const FAR: [f32; 7] = [4.0, 9.0, 16.0, 25.0, 36.0, 50.0, 66.0];

// Costs. A pixel farther away from the sign costs 0.6.
/// Of covering a sign or another name, and of each pixel of it.
const COVERED: (f32, f32) = (200.0, 30.0);
/// Of a tie, and of each pixel of it.
const TIE: (f32, f32) = (25.0, 0.3);
/// Of a tie across a sign, a name or another tie.
const CROSSED: f32 = 40.0;
/// Of a name that would be taken for the one of another place if there were no tie.
const MISTAKEN: f32 = 40.0;

impl Room {
    pub fn new(side: f32, edge: f32) -> Self {
        Self {
            side,
            edge,
            taken: Vec::new(),
            spared: Vec::new(),
            marks: Vec::new(),
        }
    }

    pub fn take(&mut self, center: Vec2, size: Vec2) {
        self.taken.push(Rect::from_center_size(center, size));
    }

    pub fn spare(&mut self, center: Vec2, size: Vec2) {
        self.spared.push(Rect::from_center_size(center, size));
    }

    pub fn mark(&mut self, at: Vec2, name: Option<usize>) {
        self.marks.push((at, name));
    }

    /// Finds the best places for all these names together.
    pub fn write(&self, names: &[Name]) -> Vec<Spot> {
        const ROUNDS: usize = 8;
        let choices: Vec<Vec<Spot>> = names
            .iter()
            .enumerate()
            .map(|(index, name)| self.choices(index, name))
            .collect();
        let reaches: Vec<Rect> = names.iter().map(Name::reach).collect();
        let neighbours: Vec<Vec<usize>> = (0..names.len())
            .map(|one| {
                let others = (0..names.len()).filter(|other| *other != one);
                others
                    .filter(|other| overlap(reaches[one], reaches[*other]) > 0.0)
                    .collect()
            })
            .collect();
        // Whoever has few good places chooses first. From then on everybody looks again whose neighbours have moved. No move is for the
        // worse, so this comes to rest.
        let mut order: Vec<usize> = (0..names.len()).collect();
        let need = |index: &usize| choices[*index].get(6).map_or(0.0, |spot| spot.cost);
        order.sort_by(|a, b| need(b).total_cmp(&need(a)));
        let mut chosen: Vec<Option<usize>> = vec![None; names.len()];
        let mut looks = vec![true; names.len()];
        let mut around: Vec<Spot> = Vec::new();
        for _ in 0..ROUNDS {
            for &index in &order {
                if !std::mem::take(&mut looks[index]) {
                    continue;
                }
                around.clear();
                around.extend(neighbours[index].iter().filter_map(|other| {
                    let spot = choices[*other][chosen[*other]?];
                    (overlap(reaches[index], spot.whole) > 0.0).then_some(spot)
                }));
                let whole_cost = |spot: &Spot| spot.cost + around.iter().map(|other| clash(spot, other)).sum::<f32>();
                let choices = &choices[index];
                let mut best = chosen[index];
                let mut least = best.map_or(f32::MAX, |now| whole_cost(&choices[now]));
                for (choice, spot) in choices.iter().enumerate() {
                    if spot.cost >= least {
                        break;
                    }
                    let cost = whole_cost(spot);
                    if cost < least {
                        (best, least) = (Some(choice), cost);
                    }
                }
                if chosen[index] != best {
                    chosen[index] = best;
                    for other in &neighbours[index] {
                        looks[*other] = true;
                    }
                }
            }
        }
        let spots = chosen.iter().zip(&choices);
        spots.filter_map(|(choice, spots)| Some(spots[(*choice)?])).collect()
    }

    /// Whether some of these names cover each other or a sign, because there are too many of them.
    pub fn is_crowded(&self, spots: &[Spot]) -> bool {
        spots.iter().enumerate().any(|(index, spot)| {
            let names = spots[..index].iter().map(|other| other.rect);
            let mut others = names.chain(self.taken.iter().copied());
            others.any(|other| !other.intersect(spot.rect).is_empty())
        })
    }

    /// Every place where this name could stand, the best one first.
    fn choices(&self, index: usize, name: &Name) -> Vec<Spot> {
        let reach = name.reach();
        let near = |rects: &[Rect]| {
            let rects = rects.iter().copied();
            rects.filter(|rect| overlap(reach, *rect) > 0.0).collect()
        };
        let others = self.marks.iter().copied();
        let near = Self {
            taken: near(&self.taken),
            spared: near(&self.spared),
            marks: others
                .filter(|(mark, owner)| *owner != Some(index) && reach.contains(*mark))
                .collect(),
            ..*self
        };
        let mut spots = Vec::new();
        for (size, lines) in name.sizes.iter().zip(1..) {
            let half = 0.5 * *size;
            let low = half + self.edge;
            let high = (self.side - low).max(low);
            let mut add = |aside: Vec2, cost: f32| {
                // Whatever is on the sheet stays on it.
                let rect = Rect::from_center_size((name.at + aside).clamp(low, high), *size);
                let tie = near.tie(name, rect);
                let from = tie.map_or(rect.min, |[from, _]| from);
                spots.push(Spot {
                    rect,
                    lines,
                    tie,
                    whole: Rect {
                        min: rect.min.min(from),
                        max: rect.max.max(from),
                    },
                    // One line is a little better than two.
                    cost: cost + 4.0 * lines as f32 + near.cost(name, rect, tie),
                });
            };
            if let Some(most) = name.across {
                across(most, |aside| add(aside, 0.02 * aside.length_squared()));
            } else {
                around(name.sign, half, add);
            }
        }
        spots.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        spots
    }

    /// The line between a name here and its place, unless everybody sees which one is meant.
    fn tie(&self, name: &Name, rect: Rect) -> Option<[Vec2; 2]> {
        /// How far away from its sign a name still belongs to it, and how much farther away all others have to be, in pixels.
        const CLOSE: f32 = 12.0;
        const CLEAR: f32 = 4.0;
        if name.across.is_some() {
            return None;
        }
        let own = away(rect, name.at);
        let others = self.marks.iter().map(|(mark, _)| away(rect, *mark));
        let other = others.fold(f32::MAX, f32::min);
        let is_clear = own <= name.sign + CLOSE && own.max(away(rect, name.place)) + CLEAR < other;
        (!is_clear).then(|| [name.at, name.at.clamp(rect.min, rect.max)])
    }

    /// Of whatever is here already.
    fn cost(&self, name: &Name, rect: Rect, tie: Option<[Vec2; 2]>) -> f32 {
        let mut cost = 0.0;
        for taken in &self.taken {
            cost += covered(rect, *taken);
            // The one that is on its own place does not count.
            if tie.is_some_and(|tie| crosses(tie, *taken)) && !taken.contains(name.at) {
                cost += CROSSED;
            }
        }
        for spared in &self.spared {
            let common = rect.intersect(*spared).size();
            cost += 0.05 * common.x * common.y;
        }
        if let Some([from, to]) = tie {
            let far = from.distance(to);
            cost += TIE.0 + TIE.1 * far;
            if self.marks.iter().any(|(mark, _)| away(rect, *mark) < far) {
                cost += MISTAKEN;
            }
        }
        cost
    }
}

/// The middles for something of this half size next to a sign, and what each costs. Straight below it is best, and every ring is farther away.
fn around(sign: f32, half: Vec2, mut add: impl FnMut(Vec2, f32)) {
    for far in FAR {
        let reach = half + sign + far;
        let ring = 0.6 * (far - FAR[0]);
        for along in [0.0, -0.35, 0.35, -0.7, 0.7, -1.0, 1.0f32] {
            let cost = ring + 2.0 * along.abs();
            add(vec2(along * half.x, reach.y), cost);
            add(vec2(along * half.x, -reach.y), cost + 0.5);
        }
        for along in [0.0, -0.6, 0.6f32] {
            let cost = ring + 2.0 * along.abs();
            add(vec2(reach.x, along * half.y), cost + 1.0);
            add(vec2(-reach.x, along * half.y), cost + 1.5);
        }
        let corner = half + 0.75 * (sign + far);
        for way in [Vec2::ONE, vec2(1.0, -1.0), vec2(-1.0, 1.0), Vec2::NEG_ONE] {
            add(way * corner, ring + 4.0);
        }
    }
}

/// The middles for a name that is written across a zone, at most so far from the middle of it.
fn across(most: f32, mut add: impl FnMut(Vec2)) {
    const ROWS: i32 = 16;
    const COLUMNS: i32 = 8;
    for row in -ROWS..=ROWS {
        for column in -COLUMNS..=COLUMNS {
            let aside = vec2(column as f32 / COLUMNS as f32, row as f32 / ROWS as f32) * most;
            if aside.length() <= most {
                add(aside);
            }
        }
    }
}

/// How much two names and their ties are in each other's way.
fn clash(one: &Spot, other: &Spot) -> f32 {
    if overlap(one.whole, other.whole) <= 0.0 {
        return 0.0;
    }
    let mut cost = covered(one.rect, other.rect);
    for (tie, rect) in [(one.tie, other.rect), (other.tie, one.rect)] {
        if tie.is_some_and(|tie| crosses(tie, rect)) {
            cost += CROSSED;
        }
    }
    if let (Some(one), Some(other)) = (one.tie, other.tie)
        && meet(one, other)
    {
        cost += CROSSED;
    }
    cost
}

fn covered(one: Rect, other: Rect) -> f32 {
    let depth = overlap(one, other);
    if depth > 0.0 {
        COVERED.0 + COVERED.1 * depth
    } else {
        0.0
    }
}

/// How many pixels they lie over each other, with a gap around them. 0 if they do not.
fn overlap(one: Rect, other: Rect) -> f32 {
    let common = one.max.min(other.max) - one.min.max(other.min) + GAP;
    common.min_element().max(0.0)
}

/// Distance between a point and something. 0 if it covers the point.
fn away(rect: Rect, at: Vec2) -> f32 {
    at.distance(at.clamp(rect.min, rect.max))
}

/// Whether a line runs over something.
fn crosses([from, to]: [Vec2; 2], rect: Rect) -> bool {
    let way = to - from;
    // The part of the line, from 0 to 1, that lies between the edges of both axes.
    let (mut enters, mut leaves) = (0.0f32, 1.0f32);
    for axis in 0..2 {
        let along = if way[axis].abs() < 1e-4 { 1e-4 } else { way[axis] };
        let [a, b] = [rect.min[axis], rect.max[axis]].map(|edge| (edge - from[axis]) / along);
        enters = enters.max(a.min(b));
        leaves = leaves.min(a.max(b));
    }
    enters < leaves
}

/// Whether two lines cross each other.
fn meet(one: [Vec2; 2], other: [Vec2; 2]) -> bool {
    let is_parted = |[from, to]: [Vec2; 2], [a, b]: [Vec2; 2]| {
        let side = |point: Vec2| (to - from).perp_dot(point - from);
        side(a) * side(b) < 0.0
    };
    is_parted(one, other) && is_parted(other, one)
}

/// Room for a name in bold letters of this size, with so much more between two of them: in one line, and in two if it is long. A little more
/// than it needs: the letters are laid out only later.
pub fn rooms_for(name: &str, size: f32, spacing: f32) -> Vec<Vec2> {
    const LONG: usize = 13;
    let width = |letter: char| match letter {
        'i' | 'l' | 'j' | '\'' | '’' | '.' | ',' | 'I' => 0.31,
        ' ' | 't' | 'f' | 'r' => 0.38,
        'm' | 'w' | 'M' | 'W' => 0.89,
        letter if letter.is_uppercase() => 0.69,
        _ => 0.56,
    };
    let wide = |words: &str| -> f32 { words.chars().map(|letter| width(letter) * size + spacing).sum() };
    let mut rooms = vec![vec2(wide(name), 1.35 * size)];
    if name.chars().count() >= LONG {
        let halves = name.match_indices(' ').map(|(gap, _)| name.split_at(gap));
        let widths = halves.map(|(first, second)| wide(first).max(wide(second.trim_start())));
        rooms.extend(widths.min_by(f32::total_cmp).map(|width| vec2(width, 2.5 * size)));
    }
    rooms
}
