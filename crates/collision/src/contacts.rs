//! What touches the body at one place, and which ways that leaves open.
//!
//! All solids are convex. A straight way that does not lead into one at its start never meets it later, so the contacts of a
//! place decide on every way out of it. The rules below weigh all of them together. A rule that knows only the last contact
//! holds the hero for good where several meet: in front of a sample of the terrain, or between a bank and a trunk.

use glam::{Vec3, vec3};

/// Six triangles meet at a sample of the terrain. The rest is for trunks, branches and roots. The sweep still stops the body
/// at a solid that finds no place here.
const MOST: usize = 16;
/// Share of a motion that leads away from the surfaces it slides on. Rounding is smaller by a factor of a thousand.
const LIFT: f32 = 1e-4;

/// What a body stands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub normal: Vec3,
    /// The branch, root or trunk; the terrain or a floor otherwise.
    pub capsule: Option<u32>,
}

/// A solid that touches the body.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    /// Points from the solid to the body.
    pub normal: Vec3,
    /// How much nearer the body is than it should be. Negative as long as there is room left.
    pub depth: f32,
    /// Index of the capsule; the terrain or a floor otherwise.
    pub capsule: Option<u32>,
}

/// Everything that touches the body at one place.
#[derive(Clone, Debug)]
pub struct Contacts {
    list: [Contact; MOST],
    count: usize,
}

impl Default for Contacts {
    fn default() -> Self {
        let none = Contact {
            normal: Vec3::Y,
            depth: 0.0,
            capsule: None,
        };
        Self {
            list: [none; MOST],
            count: 0,
        }
    }
}

impl Contacts {
    /// Triangles that lie in one plane count once. They may differ by much less than the lift. If they differ by more, a way
    /// that is open along the one leads into the other: the sweep refuses it, and the body tries it again and again.
    pub fn push(&mut self, contact: Contact) {
        const EQUAL: f32 = 0.1 * LIFT;
        let same = |known: &&mut Contact| known.normal.distance_squared(contact.normal) < EQUAL * EQUAL;
        if let Some(known) = self.list[..self.count].iter_mut().find(same) {
            known.depth = known.depth.max(contact.depth);
        } else if self.count < MOST {
            self.list[self.count] = contact;
            self.count += 1;
        }
    }

    pub fn all(&self) -> &[Contact] {
        &self.list[..self.count]
    }

    /// The shortest motion after which the body is nearer to none of them than it should be, except for `tolerated`. Zero if
    /// that is so already, and also if there is no room for it.
    ///
    /// Going out of one after the other will not do: in a corner each way out leads deeper into the next surface. The nearest
    /// point of the space that some planes leave is on one of them, on the line where two meet, or in the corner of three.
    pub fn way_out(&self, tolerated: f32) -> Vec3 {
        let plane = |contact: &Contact| (contact.normal, contact.depth - tolerated);
        let planes = || self.all().iter().map(plane);
        let clears = |way: Vec3| planes().all(|(normal, missing)| way.dot(normal) >= missing - 1e-6);
        if clears(Vec3::ZERO) {
            return Vec3::ZERO;
        }
        // Metres. Planes that meet farther away are as good as parallel, and rounding decides where they do.
        let (mut shortest, mut best) = (1.0, Vec3::ZERO);
        let mut consider = |way: Vec3| {
            if way.length() < shortest && clears(way) {
                (shortest, best) = (way.length(), way);
            }
        };
        for (index, one) in planes().enumerate() {
            consider(one.0 * one.1);
            for (next, two) in planes().enumerate().skip(index + 1) {
                consider(corner(one, two, (one.0.cross(two.0), 0.0)));
                for three in planes().skip(next + 1) {
                    consider(corner(one, two, three));
                }
            }
        }
        best
    }

    fn blocks(&self, motion: Vec3) -> bool {
        self.all().iter().any(|contact| motion.dot(contact.normal) < 0.0)
    }

    /// What is left of a motion through the air: all of it, or its part along one surface or along the line where two meet,
    /// or nothing.
    pub fn slide(&self, motion: Vec3) -> Vec3 {
        if self.blocks(motion) {
            let (part, lift) = self.open_part(motion);
            part + lift
        } else {
            motion
        }
    }

    /// The part of a blocked motion that is open, and the small lift that keeps it off the surfaces. Of all open motions it is
    /// the nearest, because each candidate is the motion without what stands at right angles to it: the longest one lacks
    /// the least.
    fn open_part(&self, motion: Vec3) -> (Vec3, Vec3) {
        let height = motion.length() * LIFT;
        let mut best = (Vec3::ZERO, Vec3::ZERO);
        let mut consider = |part: Vec3, lift: Vec3| {
            if part.length_squared() > best.0.length_squared() && !self.blocks(part + lift) {
                best = (part, lift);
            }
        };
        for (index, first) in self.all().iter().enumerate() {
            let first = first.normal;
            consider(motion - first * motion.dot(first), first * height);
            for second in &self.all()[index + 1..] {
                let line = first.cross(second.normal).normalize_or_zero();
                consider(line * motion.dot(line), (first + second.normal) * height);
            }
        }
        best
    }

    /// The ground that the contacts offer together. They carry the hero if the steepest way down that they leave open is no
    /// steeper than the limit, whose cosine is `walkable`. Without this rule he would fall forever in a fork or a ravine,
    /// where every single surface is too steep.
    pub fn support(&self, walkable: f32) -> Option<Ground> {
        if !self.blocks(Vec3::NEG_Y) {
            return None;
        }
        let way = self.open_part(Vec3::NEG_Y).0.normalize_or_zero();
        // Up, seen across the way down. Its length is the cosine of the slope of that way.
        let up = Vec3::Y - way * way.y;
        let flattest = self.all().iter().max_by(|a, b| a.normal.y.total_cmp(&b.normal.y))?;
        (up.length() >= walkable).then(|| Ground {
            normal: up.normalize(),
            capsule: flattest.capsule,
        })
    }

    /// Straight on along the horizontal `path`, as steeply as the gentle surfaces that touch demand, or `ground` when none
    /// touches. Nothing if anything blocks that.
    pub fn ahead(&self, path: Vec3, ground: Vec3, walkable: f32) -> Option<Vec3> {
        let climb = |floor: &Vec3| -path.dot(*floor) / floor.y;
        let floors = self
            .all()
            .iter()
            .map(|contact| contact.normal)
            .filter(|normal| normal.y >= walkable);
        let steepest = floors.max_by(|a, b| climb(a).total_cmp(&climb(b))).unwrap_or(ground);
        let way = follow(path, steepest);
        (!self.blocks(way)).then_some(way)
    }

    /// Along a line where two surfaces meet: the open one that keeps most of the horizontal `path` and does not rise more
    /// steeply than the limit. This is the foot of a wall, and also the groove between two walls.
    pub fn aside(&self, path: Vec3, ground: Vec3, walkable: f32) -> Option<Vec3> {
        let touched = self.all().iter().map(|contact| contact.normal);
        let floating = !touched.clone().any(|normal| normal.y >= walkable);
        let surfaces = touched.chain(floating.then_some(ground));
        let height = path.length() * LIFT;
        let (mut most, mut best) = (0.0, None);
        for (index, first) in surfaces.clone().enumerate() {
            for second in surfaces.clone().skip(index + 1) {
                if first.y < walkable && second.y < walkable && !carry(first, second) {
                    continue;
                }
                let line = first.cross(second).normalize_or_zero();
                let line = line * line.dot(path).signum();
                // The cosine of its slope.
                let flat = vec3(line.x, 0.0, line.z).length();
                if flat < 1e-3 || (line.y > 0.0 && flat < walkable) {
                    continue;
                }
                let covered = line.dot(path) / flat;
                let way = line * covered + (first + second) * height;
                if covered > most && !self.blocks(way) {
                    (most, best) = (covered, Some(way));
                }
            }
        }
        best
    }
}

/// Where three planes meet. Each is given by a normal and by how far it is along that normal.
fn corner(one: (Vec3, f32), two: (Vec3, f32), three: (Vec3, f32)) -> Vec3 {
    let across = two.0.cross(three.0);
    (across * one.1 + three.0.cross(one.0) * two.1 + one.0.cross(two.0) * three.1) / one.0.dot(across)
}

/// Whether two surfaces carry a body together, that is, whether both push it up. If only one does, the body slides down along
/// that one and away from the other.
fn carry(one: Vec3, other: Vec3) -> bool {
    let along = one.dot(other);
    one.y > along * other.y && other.y > along * one.y
}

/// Turns a horizontal path so that it follows the ground. Its length, and with it the speed, stays the same.
pub fn follow(path: Vec3, ground: Vec3) -> Vec3 {
    let along = path - Vec3::Y * (path.dot(ground) / ground.y);
    (along.normalize_or_zero() + ground * LIFT) * path.length()
}

#[cfg(test)]
mod tests {
    use ts_core::Rng;

    use super::*;

    fn direction(rng: &mut Rng) -> Vec3 {
        loop {
            let found = Vec3::from_array([0; 3].map(|_| rng.range(-1.0, 1.0)));
            if (0.1..1.0).contains(&found.length()) {
                return found.normalize();
            }
        }
    }

    fn touching(normals: &[Vec3]) -> Contacts {
        let mut contacts = Contacts::default();
        for normal in normals {
            contacts.push(Contact {
                normal: normal.normalize(),
                depth: 0.0,
                capsule: None,
            });
        }
        contacts
    }

    #[test]
    fn the_way_out_is_the_shortest_that_clears_everything() {
        let mut rng = Rng::new(3, "test");
        let (mut stayed, mut left, mut closed) = (0, 0, 0);
        for _ in 0..3000 {
            let mut contacts = Contacts::default();
            for _ in 0..1 + rng.below(6) {
                contacts.push(Contact {
                    normal: direction(&mut rng),
                    depth: rng.range(-2e-4, 1e-3),
                    capsule: None,
                });
            }
            let tolerated = rng.range(0.0, 4e-4);
            let clears = |way: Vec3, spare: f32| {
                let clears = |contact: &Contact| way.dot(contact.normal) >= contact.depth - tolerated - spare;
                contacts.all().iter().all(clears)
            };
            let way = contacts.way_out(tolerated);
            let open = clears(way, 2e-6);
            assert!(open || way == Vec3::ZERO, "{way} leaves {contacts:?}");
            stayed += u32::from(open && way == Vec3::ZERO);
            left += u32::from(way != Vec3::ZERO);
            closed += u32::from(!open);
            // No other way is shorter, whether it is taken from anywhere or from next to this one.
            for try_ in 0..400 {
                let (from, length) = if try_ % 2 == 0 { (way, 1e-3) } else { (Vec3::ZERO, 1e-1) };
                let other = from + direction(&mut rng) * rng.range(0.0, length);
                assert!(
                    !clears(other, 0.0) || (open && way.length() < other.length() + 1e-5),
                    "{other} is shorter than {way}: {contacts:?}"
                );
            }
        }
        assert!(
            stayed > 100 && left > 1000 && closed > 100,
            "{stayed} stayed, {left} left, {closed} closed"
        );
    }

    #[test]
    fn a_slide_is_the_nearest_motion_that_is_open() {
        let mut rng = Rng::new(1, "test");
        let (mut slid, mut stopped) = (0, 0);
        for _ in 0..2000 {
            let normals: Vec<Vec3> = (0..1 + rng.below(6)).map(|_| direction(&mut rng)).collect();
            let contacts = touching(&normals);
            let motion = direction(&mut rng);
            let slide = contacts.slide(motion);
            assert!(!contacts.blocks(slide), "{slide} leads into {contacts:?}");
            slid += u32::from(slide != motion && slide != Vec3::ZERO);
            stopped += u32::from(slide == Vec3::ZERO);
            // No other open motion comes closer to the one asked for, whether it is taken from anywhere or from next to the
            // slide.
            for try_ in 0..400 {
                let other = if try_ % 2 == 0 {
                    direction(&mut rng) * rng.unit()
                } else {
                    slide + direction(&mut rng) * rng.range(0.0, 0.1)
                };
                assert!(
                    contacts.blocks(other) || other.distance(motion) > slide.distance(motion) - 3.0 * LIFT,
                    "{other} is nearer to {motion} than {slide}: {contacts:?}"
                );
            }
        }
        assert!(slid > 500 && stopped > 100, "{slid} motions slid, {stopped} stopped");
    }

    #[test]
    fn planes_count_once_only_if_they_are_the_same() {
        let turned = |angle: f32| vec3(angle, 1.0, 0.0);
        assert_eq!(touching(&[0.0, 1e-6, -1e-6].map(turned)).all().len(), 1);
        // Half a millimetre over one metre is more than the sweep forgives.
        assert_eq!(touching(&[0.0, 5e-4, -5e-4].map(turned)).all().len(), 3);
        // Of two that are one behind the other, the nearer one counts.
        let mut both = Contacts::default();
        for depth in [1e-4, 3e-4, 2e-4] {
            both.push(Contact {
                normal: Vec3::Y,
                depth,
                capsule: None,
            });
        }
        assert_eq!((both.all().len(), both.all()[0].depth), (1, 3e-4));
    }

    #[test]
    fn the_steepest_gentle_surface_decides_how_steeply_he_climbs() {
        let (low, high) = (vec3(-0.2, 1.0, 0.0), vec3(-0.6, 1.0, 0.0));
        for normals in [[low, high], [high, low]] {
            let ahead = touching(&normals)
                .ahead(Vec3::X * 0.1, Vec3::Y, 0.64)
                .expect("nothing blocks");
            assert!((ahead.y / ahead.x - 0.6).abs() < 1e-3, "{ahead}");
            assert!((ahead.length() - 0.1).abs() < 1e-4, "{ahead}");
        }
    }

    #[test]
    fn a_path_that_ends_at_the_contact_leaves_nothing_to_run() {
        let contacts = touching(&[vec3(0.6, 0.8, 0.0), Vec3::X]);
        assert_eq!(contacts.ahead(Vec3::ZERO, Vec3::Y, 0.64), Some(Vec3::ZERO));
        assert_eq!(contacts.aside(Vec3::ZERO, Vec3::Y, 0.64), None);
        assert_eq!(contacts.slide(Vec3::ZERO), Vec3::ZERO);
    }
}
