//! A journey: the hero goes by himself to a place that is farther away than one search on foot looks, over the ground and over the vines.
//!
//! The far map (`ts_nav::Atlas`) answers with a few legs. Each of them is a goal like that of a click, so everything about running, leaping,
//! swinging and letting go is where it always was, and this file only says what comes next. The next kind of way (a raft, a lift) is one more
//! [`Link`] in [`links`].

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use ts_collision::{Floor, STEP_SECONDS, Solids};
use ts_contracts::{Banner, Body, GoalAt, Hero, Hunted, Journey, Phase, Realm, Travel, Vine, Vines};
use ts_nav::{Answer, Arrival, Atlas, Circle, Leg, Link, Rates, Ways};
use ts_traversal::{flat, tuning};

use super::{Goal, Paths, Press, Step};
use crate::people::{self, People};
use crate::pointer;

/// What ends a journey before he is there, and what the display says about it.
const ENEMIES: Banner = Banner {
    text: "viaggio-interrotto",
};
const NO_WAY: Banner = Banner { text: "viaggio-fermo" };

/// The far map of this forest.
pub struct Far {
    atlas: Atlas,
    /// Every vine and every ladder, once in each direction.
    links: Vec<Link>,
    /// Upper ends and lengths of the vines for which it was made.
    vines: Vec<(Vec3, f32)>,
    /// What a journey keeps out of as long as the lord of this number lives.
    arenas: Vec<Option<Circle>>,
    /// Every square has been looked at.
    is_known: bool,
}

impl Far {
    pub fn new(ways: &Ways, realm: &Realm, vines: &Vines) -> Self {
        let tuning = tuning();
        let rates = Rates {
            run: tuning.run.speed,
            vines: tuning.journey.vines,
            water: 1.0 / tuning.wade.speed,
            deep: tuning.wade.deep,
        };
        let links = links(&realm.solids, &vines.0);
        let arena = |name: &String| {
            let mark = realm.places.landmarks.iter().find(|mark| mark.name == name)?;
            Some(Circle {
                middle: mark.center,
                radius: mark.radius + tuning.journey.apart,
            })
        };
        Self {
            atlas: Atlas::new(ways, &realm.solids, links.clone(), rates),
            links,
            vines: vines.0.iter().map(|vine| (vine.anchor, vine.length)).collect(),
            arenas: tuning.journey.lords.iter().map(arena).collect(),
            is_known: false,
        }
    }

    #[cfg(test)]
    pub fn is_known(&self) -> bool {
        self.is_known
    }

    /// Whether it was made for these vines, wherever they sway.
    pub fn is_of(&self, vines: &Vines) -> bool {
        let now = vines.0.iter().map(|vine| (vine.anchor, vine.length));
        self.vines.iter().copied().eq(now)
    }

    /// The arenas whose lord still lives. The bits of `beaten` belong to those that do not.
    fn avoided(&self, beaten: u32) -> impl Iterator<Item = Circle> + '_ {
        let arenas = self.arenas.iter().enumerate();
        arenas.filter_map(move |(lord, arena)| arena.filter(|_| beaten & (1 << lord) == 0))
    }

    /// Where the hero leaps to a vine that swings, if somebody means its end in the air: the nearest place from which it is taken.
    fn before_vine(&self, end: Vec3, soles: Vec3, vines: &Vines) -> Option<Vec3> {
        /// Nothing else is so close to the end of a vine that nobody holds.
        const HERE: f32 = 0.5;
        let is_it = |link: &&Link| {
            let (anchor, length) = self.vines[link.by];
            !vines.0[link.by].is_ladder && (anchor - Vec3::Y * length).distance(end) < HERE
        };
        let places = self.links.iter().filter(is_it).map(|link| link.from);
        places.min_by(|one, other| one.distance(soles).total_cmp(&other.distance(soles)))
    }
}

/// Where every vine leads, once in each direction. One that joins nothing is left out.
fn links(solids: &Solids, vines: &[Vine]) -> Vec<Link> {
    let tuning = tuning();
    let both_ways = vines.iter().enumerate().filter_map(|(by, vine)| {
        let (ends, seconds) = if vine.is_ladder {
            let [foot, top] = up(solids, vine)?;
            ([(foot, top), (top, foot)], 1.0 + (top.y - foot.y) / tuning.climb.speed)
        } else {
            (across(solids.floors(), vine)?, tuning.journey.swing)
        };
        Some(ends.map(|(from, to)| Link { from, to, by, seconds }))
    });
    both_ways.flatten().collect()
}

/// The foot of a ladder and its upper end, on the level of the platform to which [`Step::begin_climb`] leads.
fn up(solids: &Solids, ladder: &Vine) -> Option<[Vec3; 2]> {
    let end = ladder.anchor - Vec3::Y * ladder.length;
    let floors = solids.floors().iter().filter(|floor| {
        let is_above = floor.center.y > end.y + 1.0 && floor.center.y < ladder.anchor.y + 0.5;
        is_above && flat(floor.center - end).length() < floor.radius + 1.0
    });
    let high = floors.map(|floor| floor.center.y).max_by(f32::total_cmp)?;
    let foot = pointer::below(solids, end);
    Some([foot, foot.with_y(high)])
}

/// The two platforms between which a vine hangs: where one leaps off each of them, and where one lands on the other.
fn across(floors: &[Floor], vine: &Vine) -> Option<[(Vec3, Vec3); 2]> {
    /// Metres from the rims to where one leaps and lands.
    const OFF: f32 = 0.4;
    const ON: f32 = 0.8;
    /// Cosine of the angle between the ways to both of them.
    const OPPOSITE: f32 = -0.6;
    let end = vine.anchor - Vec3::Y * vine.length;
    // As far as `Step::vine_to` looks
    let reach = tuning().leap.reach + 1.0;
    let gap = |floor: &Floor| flat(end - floor.center).length() - floor.radius;
    let near: Vec<&Floor> = floors
        .iter()
        .filter(|floor| (-6.0..4.0).contains(&(end.y - floor.center.y)) && gap(floor) < reach)
        .collect();
    let towards = |floor: &Floor| flat(floor.center - end).normalize_or_zero();
    let pairs = near.iter().enumerate().flat_map(|(number, one)| {
        let others = near[number + 1..].iter();
        let others = others.filter(|other| towards(one).dot(towards(other)) < OPPOSITE);
        others.map(|other| (gap(one) + gap(other), *one, *other))
    });
    let (_, one, other) = pairs.min_by(|a, b| a.0.total_cmp(&b.0))?;
    let way = flat(other.center - one.center).normalize();
    let on = |floor: &Floor, side: f32, inside: f32| floor.center + way * side * (floor.radius - inside);
    Some([
        (on(one, 1.0, OFF), on(other, -1.0, ON)),
        (on(other, -1.0, OFF), on(one, 1.0, ON)),
    ])
}

/// Looks at the forest while nothing else happens, so that a journey begins without waiting: more of it as long as nobody plays. A question that
/// waits meanwhile, or for which nobody waits any longer, gets the same answer.
pub fn look_around(
    realm: Res<Realm>,
    mut paths: ResMut<Paths>,
    phase: Option<Res<State<Phase>>>,
    heroes: Query<&Body, With<Hero>>,
) {
    let Paths { ways, far } = &mut *paths;
    if far.is_known {
        return;
    }
    let looks = &tuning().journey.looks;
    let is_running = phase.is_some_and(|phase| *phase.get() == Phase::Running);
    let squares = if is_running { looks.game } else { looks.menu };
    let around = heroes.iter().next().map_or(realm.places.start, |body| body.mover.feet);
    far.is_known = far.atlas.prepare(ways, &realm.solids, around, squares);
}

/// Nobody is on the way any longer, because the game is over.
pub fn forget(mut journey: ResMut<Journey>) {
    *journey = Journey::default();
}

/// Who asks for a journey, who ends it, and who wants to know how it goes.
#[derive(SystemParam)]
pub struct Asked<'w, 's> {
    travels: MessageReader<'w, 's, Travel>,
    goal: Res<'w, GoalAt>,
    hunted: Res<'w, Hunted>,
    pub journey: ResMut<'w, Journey>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// For ground under his feet or a vine in his hands: a question begins there.
    Waits,
    /// For an answer
    Looks,
    Goes,
}

/// A far way that the hero is on.
pub struct Trip {
    /// Where to, as it was asked for.
    to: Vec3,
    /// It began with a click in the picture. If an enemy comes near, he only runs on as after every other click.
    is_click: bool,
    stage: Stage,
    /// Where the question began. If a vine was in his hands: on one of the platforms that it joins, or at the foot of the ladder.
    from: Vec3,
    held: Option<usize>,
    legs: Vec<Leg>,
    /// Number of the leg that he is on.
    leg: usize,
    /// The vine of this leg has been in his hands.
    is_taken: bool,
    /// The platform on which he set out for the end of this leg.
    floor: Option<Floor>,
    was_on_foot: bool,
    /// Seconds until he looks again whether something can be left out.
    look: f32,
    /// Seconds since he has got on, and where that was.
    idle: f32,
    mark: Vec3,
    /// How often he had to look for another way, and the vine that he has missed.
    tries: u32,
    missed: Option<usize>,
}

impl Trip {
    /// Seconds between two looks ahead.
    const LOOK: f32 = 0.5;

    fn new(to: Vec3, is_click: bool) -> Self {
        Self {
            to,
            is_click,
            stage: Stage::Waits,
            from: to,
            held: None,
            legs: Vec::new(),
            leg: 0,
            is_taken: false,
            floor: None,
            was_on_foot: true,
            look: 0.0,
            idle: 0.0,
            mark: to,
            tries: 0,
            missed: None,
        }
    }

    pub fn to(&self) -> Vec3 {
        self.to
    }

    /// The vine that he makes for.
    pub fn next_vine(&self) -> Option<usize> {
        let leg = self.legs.get(self.leg).filter(|_| self.stage == Stage::Goes)?;
        leg.by.filter(|_| !self.is_taken)
    }

    /// What is left of the way, once it is known.
    fn ahead(&self) -> &[Leg] {
        if self.stage == Stage::Goes {
            &self.legs[self.leg..]
        } else {
            &[]
        }
    }
}

/// Why a journey is over.
enum End {
    There,
    /// No way leads there, or he does not get on.
    Blocked,
}

impl Step<'_, '_> {
    /// Begins the journey that somebody asks for. Ends the one that he is on, however it has begun, as soon as the player does anything
    /// himself, he is hurt, or an enemy who knows of him is near. To take the other weapon in hand or to drink does not lead anywhere, so
    /// for that he does not stop.
    pub(super) fn heed(&mut self, asked: &mut Asked, wound: Option<bool>, people: &People) {
        let intent = self.intent;
        let mut to = asked.travels.read().last().map(|travel| travel.0);
        self.is_hunted = asked.hunted.0.is_some_and(|metres| metres < self.tuning.journey.alone);
        let steers = self.keys().is_some() || intent.main;
        // Whether he does not get there because of an enemy
        let mut is_stopped = false;
        if self.motion.trip.is_none() {
            // Keys also take over from what is left of a journey: the enemy who has ended it may wait where this vine leads.
            if self.keys().is_some() && self.motion.follows_leftover() {
                self.give_up();
            }
            to = to.or(asked.goal.0.filter(|_| intent.travel));
        } else if steers || intent.dodge || intent.travel || intent.powers.contains(&true) {
            self.end_journey();
            if steers {
                self.give_up();
            }
        } else if let Some(is_blow) = wound {
            self.end_journey();
            // Nobody else hurts him than an enemy, except a fall.
            is_stopped = is_blow || self.is_hunted;
        } else if self.is_hunted {
            is_stopped = !self.runs_on();
        }
        // Nobody is sent away from an enemy.
        is_stopped |= self.is_hunted && to.is_some();
        if is_stopped {
            self.out.banners.write(ENEMIES);
        }
        let Some(to) = to.filter(|_| !self.is_hunted) else {
            return;
        };
        let to = self.far.before_vine(to, self.soles(), self.vines).unwrap_or(to);
        self.set_out(to, false);
        // Whoever is sent to somebody stops before her.
        let is_there = |(_, place): &(Entity, Vec3)| place.distance(to) < 1.0;
        self.visit(people::places(people).find(is_there));
    }

    /// The player goes on from here. Whoever runs or falls wants to go nowhere any longer. Whoever is on a vine or a ladder, or leaps to one,
    /// still gets to its other end, because nobody wants to be left hanging there: [`Self::travel`] stops him where he comes down.
    pub(super) fn end_journey(&mut self) -> Option<Trip> {
        let trip = self.motion.trip.take()?;
        self.far.atlas.forget();
        if self.goes_on_foot() {
            self.give_up();
        } else {
            self.motion.leftover = self.motion.goal;
        }
        Some(trip)
    }

    /// An enemy near by ends the journey. Returns whether that does not stop him: it was only a click, and he follows that one as he does
    /// every other, if one gets there on foot. Towards a platform he would only get to the rim of his own and stand there without a word.
    fn runs_on(&mut self) -> bool {
        let here = self.goes_on_foot().then(|| self.platform_at(self.soles()));
        let click = self.end_journey().filter(|trip| trip.is_click);
        let click = click.filter(|trip| here == Some(self.platform_at(trip.to)));
        if let Some(trip) = &click {
            self.motion.goal = Some(Goal::Place(trip.to));
            self.begin_anew();
        }
        click.is_some()
    }

    /// Whether the way to a place that was clicked is one for the far map: it is longer than one search looks, or leads up to a platform to
    /// which no single vine leads. Before an enemy nobody wants to go a way that he does not see.
    pub(super) fn is_far(&self, place: Vec3) -> bool {
        let soles = self.soles();
        let is_up_there = || {
            let floor = self.platform_at(place);
            self.motion.arrival == Arrival::Near && floor.is_some() && floor != self.platform_at(soles)
        };
        let is_long = flat(place - soles).length() > self.tuning.journey.far;
        !self.is_hunted && self.motion.by.is_none() && (is_long || is_up_there())
    }

    /// Whoever hangs on a vine and has clicked on a platform to which it does not lead, or on the ground far away, goes on from there by
    /// himself. Towards everything else he swings, and the player lets go.
    pub(super) fn looks_farther(&mut self, vine: usize) {
        let Some(Goal::Place(place)) = self
            .motion
            .goal
            .filter(|_| self.motion.trip.is_none() && !self.is_hunted)
        else {
            return;
        };
        let is_beyond = match self.platform_at(place) {
            Some(floor) => {
                let mut links = self.far.links.iter().filter(|link| link.by == vine);
                !links.any(|link| self.platform_at(link.to) == Some(floor))
            }
            None => flat(place - self.soles()).length() > self.tuning.journey.far,
        };
        if is_beyond {
            self.set_out(place, true);
        }
    }

    /// Sends the hero on a journey. Until the answer comes he already runs, as far as he sees.
    pub(super) fn set_out(&mut self, to: Vec3, is_click: bool) {
        self.far.atlas.forget();
        self.motion.trip = Some(Trip::new(to, is_click));
        if is_click {
            return;
        }
        (self.motion.clicked, self.motion.foe, self.motion.press) = (None, None, Press::Nothing);
        if self.is_on_foot() {
            self.motion.goal = Some(Goal::Place(to));
            self.motion.is_retry = false;
            self.begin_anew();
            self.find_way();
        }
    }

    /// One step of the journey: what comes next, before he does it.
    pub(super) fn travel(&mut self) {
        let Some(mut trip) = self.motion.trip.take() else {
            // It has ended on a vine, and here he has come down.
            if self.is_on_foot() {
                if self.motion.follows_leftover() {
                    self.give_up();
                }
                self.motion.leftover = None;
            }
            return;
        };
        let end = match trip.stage {
            Stage::Waits => self.ask_the_way(&mut trip),
            Stage::Looks => self.hear_the_way(&mut trip),
            Stage::Goes => self.go_on_journey(&mut trip),
        };
        trip.was_on_foot = self.is_on_foot();
        match end {
            None => self.motion.trip = Some(trip),
            Some(End::There) => {}
            Some(End::Blocked) => {
                self.give_up();
                self.out.banners.write(NO_WAY);
            }
        }
    }

    /// Asks the far map as soon as there is a place where the way can begin.
    fn ask_the_way(&mut self, trip: &mut Trip) -> Option<End> {
        trip.held = self.motion.vine();
        trip.from = match trip.held {
            Some(vine) => match self.far.links.iter().find(|link| link.by == vine) {
                Some(link) => link.from,
                None => return Some(End::Blocked),
            },
            None if self.is_on_foot() => self.soles(),
            None => return None,
        };
        let avoid: Vec<Circle> = self.far.avoided(self.beaten).collect();
        self.far.atlas.ask(trip.from, trip.to, &avoid);
        trip.stage = Stage::Looks;
        self.hear_the_way(trip)
    }

    fn hear_the_way(&mut self, trip: &mut Trip) -> Option<End> {
        /// Whoever has run on so far meanwhile asks again from where he is. By now nearly everything there is known.
        const FAR: f32 = 8.0;
        let squares = self.tuning.journey.looks.asked;
        let Answer::Way(legs) = self.far.atlas.go_on(self.ways, self.solids, squares)? else {
            // After a click he runs as near as he gets without that, and the player sees where it ends.
            let runs_on = trip.is_click && self.motion.goal == Some(Goal::Place(trip.to));
            return Some(if runs_on { End::There } else { End::Blocked });
        };
        let (soles, vine) = (self.soles(), self.motion.vine());
        let has_run_on = vine.is_none() && flat(soles - trip.from).length() > FAR;
        if vine != trip.held || has_run_on || (vine.is_none() && !self.is_on_foot()) {
            if has_run_on && self.is_on_foot() {
                self.give_up();
            }
            trip.stage = Stage::Waits;
            return None;
        }
        trip.legs = legs;
        if !trip.is_click {
            self.stop_before_arena(trip);
        }
        trip.stage = Stage::Goes;
        let Some(vine) = vine else {
            return self.next_leg(trip, 0);
        };
        // The vine is in his hands already. Either it is the first one of the way, or he has to get back first.
        if trip.legs.first().is_none_or(|leg| leg.by != Some(vine)) {
            let (to, by) = (trip.from, Some(vine));
            trip.legs.insert(0, Leg { to, by });
        }
        let to = trip.legs[0].to;
        (trip.leg, trip.is_taken) = (0, true);
        self.get_on(trip);
        self.motion.goal = Some(Goal::Place(to));
        self.begin_anew();
        self.turn_on_vine(to.y > soles.y);
        None
    }

    /// Whoever is sent to a living lord stops at the edge of his arena. What happens there is for the player to decide. With a click right
    /// into it he has decided.
    fn stop_before_arena(&self, trip: &mut Trip) {
        /// Where a leg is looked at. Half a metre more or less does not matter here.
        const PARTS: u32 = 64;
        let is_in = |place: Vec3, arena: &Circle| flat(place - arena.middle).length() < arena.radius;
        for arena in self.far.avoided(self.beaten) {
            if !is_in(trip.to, &arena) || is_in(trip.from, &arena) {
                continue;
            }
            let mut from = trip.from;
            for number in 0..trip.legs.len() {
                let Leg { to, by } = trip.legs[number];
                let places = (0..=PARTS).map(|part| from.lerp(to, part as f32 / PARTS as f32));
                let mut outside = places.take_while(|place| !is_in(*place, &arena));
                let (count, last) = outside.by_ref().fold((0, from), |(count, _), place| (count + 1, place));
                if count <= PARTS {
                    trip.legs.truncate(number);
                    if by.is_none() {
                        let to = pointer::below(self.solids, last);
                        trip.legs.push(Leg { to, by });
                    }
                    break;
                }
                from = to;
            }
        }
    }

    /// The way leads on from here with this leg, or with a later one if there is nothing in between.
    fn next_leg(&mut self, trip: &mut Trip, leg: usize) -> Option<End> {
        if leg >= trip.legs.len() {
            self.give_up();
            return Some(End::There);
        }
        let skipped = self
            .far
            .atlas
            .ahead(self.ways, self.solids, self.soles(), &trip.legs[leg..]);
        self.take_leg(trip, leg + skipped);
        None
    }

    fn take_leg(&mut self, trip: &mut Trip, leg: usize) {
        let Leg { to, by } = trip.legs[leg];
        (trip.leg, trip.is_taken, trip.floor) = (leg, false, self.floor_around(self.soles()));
        self.get_on(trip);
        self.motion.goal = Some(Goal::Place(to));
        self.motion.is_retry = false;
        self.begin_anew();
        self.motion.by = by;
        self.find_way();
    }

    fn get_on(&self, trip: &mut Trip) {
        (trip.look, trip.idle, trip.mark) = (Trip::LOOK, 0.0, self.soles());
    }

    fn go_on_journey(&mut self, trip: &mut Trip) -> Option<End> {
        /// So far a hero gets before one says that he has got on.
        const ON: f32 = 1.0;
        /// Closer than this to the end of the way he is there. Before somebody he stops earlier.
        const THERE: f32 = 0.3;
        const NEAR: f32 = 2.0;
        let (journey, soles, leg) = (&self.tuning.journey, self.soles(), trip.legs[trip.leg]);
        trip.is_taken |= leg.by.is_some() && self.motion.vine() == leg.by;
        trip.idle += STEP_SECONDS;
        if !self.is_on_foot() {
            // On a vine he waits for the right moment, and that may take a while.
            return (trip.idle > journey.hangs).then_some(End::Blocked);
        }
        if !trip.was_on_foot {
            self.get_on(trip);
            if trip.is_taken && self.is_around(leg.to) {
                return self.next_leg(trip, trip.leg + 1);
            }
            if trip.is_taken || self.floor_around(soles) != trip.floor {
                // He has come down somewhere else. If that happens twice, this vine is none for him.
                let is_missed = leg.by.is_some() && std::mem::replace(&mut trip.missed, leg.by) == leg.by;
                return self.look_again(trip, is_missed.then_some(leg));
            }
        }
        if flat(soles - trip.mark).length() > ON {
            (trip.idle, trip.mark) = (0.0, soles);
        }
        let waits = leg.by.is_some_and(|vine| self.comes_back(vine));
        let patience = journey.stuck + if waits { self.tuning.leap.waits } else { 0.0 };
        let has_stopped = self.motion.goal.is_none();
        let is_stuck = has_stopped || trip.idle > patience;
        if leg.by.is_some() {
            return if is_stuck {
                self.look_again(trip, Some(leg))
            } else {
                None
            };
        }
        let (is_last, gap) = (trip.leg + 1 == trip.legs.len(), flat(leg.to - soles).length());
        let has_come = gap < THERE || (has_stopped && gap < NEAR);
        if is_last && has_come {
            return Some(End::There);
        }
        trip.look -= STEP_SECONDS;
        // Shortly before a corner he does not brake if he already sees the next one from there. Without a free line the way on foot might
        // lead right through an arena or a lake.
        if !is_last && (gap < journey.corner || trip.look <= 0.0) {
            trip.look = Trip::LOOK;
            let legs = &trip.legs[trip.leg..];
            let ahead = self.far.atlas.ahead(self.ways, self.solids, soles, legs);
            let ahead = trip.leg + ahead.max(usize::from(has_come));
            if ahead > trip.leg {
                self.take_leg(trip, ahead);
                return None;
            }
        }
        if is_stuck {
            // Not what lies at the end of the leg is in his way, but what stands before him.
            let ahead = self.motion.walk.ahead(soles).map_or(leg.to, |(way, _)| soles + way);
            return self.look_again(trip, Some(Leg { to: ahead, by: None }));
        }
        None
    }

    /// He does not get on. Without what is in the way there may be another one.
    fn look_again(&mut self, trip: &mut Trip, closed: Option<Leg>) -> Option<End> {
        trip.tries += 1;
        if trip.tries > self.tuning.journey.tries {
            return Some(End::Blocked);
        }
        if let Some(leg) = closed {
            self.far.atlas.close(self.soles(), leg);
        }
        self.give_up();
        self.ask_the_way(trip)
    }

    /// The platform on which somebody stands, though perhaps with half a foot over its rim.
    fn floor_around(&self, place: Vec3) -> Option<Floor> {
        const HALF_A_FOOT: f32 = 0.5;
        let mut floors = self.solids.floors().iter();
        let found = floors.find(|floor| {
            let is_level = (floor.center.y - place.y).abs() < 0.5;
            is_level && flat(floor.center - place).length() <= floor.radius + HALF_A_FOOT
        });
        found.copied()
    }

    /// Whether he has come down where a vine was to lead him: anywhere on the same platform, or close by on the ground.
    fn is_around(&self, place: Vec3) -> bool {
        const NEAR: f32 = 3.0;
        let floor = self.floor_around(place);
        floor == self.floor_around(self.soles()) && (floor.is_some() || place.distance(self.soles()) < NEAR)
    }

    /// Tells everybody how the journey goes. Changes nothing as long as nobody would see a difference.
    pub(super) fn report(&self, journey: &mut ResMut<Journey>) {
        /// Metres that are shown.
        const SHOWN: f32 = 1.0;
        let Some(trip) = &self.motion.trip else {
            if journey.to.is_some() {
                **journey = Journey::default();
            }
            return;
        };
        let (legs, mut here) = (trip.ahead(), self.soles());
        let ends = legs.iter().map(|leg| leg.to);
        let far = |from: &mut Vec3, to: Vec3| flat(to - std::mem::replace(from, to)).length();
        let metres = if legs.is_empty() {
            far(&mut here, trip.to)
        } else {
            ends.clone().map(|to| far(&mut here, to)).sum()
        };
        let is_looking = trip.stage != Stage::Goes;
        let is_known = (journey.to, journey.is_looking, journey.route.len()) == (Some(trip.to), is_looking, legs.len());
        if is_known && (journey.metres - metres).abs() < SHOWN {
            return;
        }
        let journey = &mut **journey;
        (journey.to, journey.is_looking, journey.metres) = (Some(trip.to), is_looking, metres);
        journey.route.clear();
        journey.route.extend(ends);
    }
}
