//! Every movement of the hero, 60 times a second.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use ts_collision::{Floor, Nearby, STEP_SECONDS, Solids};
use ts_contracts::{
    Act, Body, Burst, Conditions, Dash, Deed, Effect, Enemy, Game, Harm, Hero, Intent, MainAction, MainCamera,
    PlaySound, Realm, Shake, Sound, Strike, Target, Vines, Way, Wound,
};
use ts_nav::{Arrival, Walk, Ways};
use ts_traversal::{
    Flight, Help, Mark, Tuning, bend, distance_to_grip, flat, is_free, leap, ledge, push_towards, release, tuning,
};

use crate::pointer::{self, Met, Shown, Spot};
use crate::vines::Ropes;

/// The ways on foot through this forest.
#[derive(Resource)]
pub struct Paths(Ways);

pub fn know_the_ways(mut commands: Commands, realm: Res<Realm>) {
    commands.insert_resource(Paths(Ways::new(&realm.solids, crate::hero::shape())));
}

/// How the hero moves in this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// On foot, or falling.
    Foot,
    /// On an arc that was planned and takes `left` more steps. The hands take hold of `vine` within `grip` metres of it.
    Flight { left: u32, vine: Option<usize>, grip: f32 },
    /// Hangs on a vine. The hands that caught it beside its lower end still are `slack` away from there.
    Swing { vine: usize, slack: Vec3 },
    /// Climbs a vine. `line` is where the body is, seen from above, and the soles stay between `low` and `high`.
    Climb {
        vine: usize,
        line: Vec3,
        low: f32,
        high: f32,
        /// Up 1, down −1.
        up: f32,
    },
    /// Rushes along `way`, a velocity, and steers nothing.
    Rush {
        way: Vec3,
        left: f32,
        seconds: f32,
        is_dodge: bool,
    },
}

/// Where the last click sends the hero. It stays until he is there or finds no way, or until the player wants something else.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Goal {
    Place(Vec3),
    /// Straight there, over the rim of a platform.
    Down(Vec3),
    /// Into the hands. One that is climbed: to its end.
    Vine(usize),
}

/// What the button went down on, as long as it is held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Press {
    #[default]
    Nothing,
    Ground,
    /// The goal has moved with the pointer since then.
    Following,
}

/// What the movement remembers from step to step.
#[derive(Component)]
pub struct Motion {
    pub mode: Mode,
    goal: Option<Goal>,
    /// The vine to which the way on foot leads, if nobody gets to the place of the goal otherwise. A part of the plan, not of the
    /// goal: the plan begins anew wherever the hero gets ground under his feet or a vine into his hands.
    by: Option<usize>,
    walk: Walk,
    /// Where the current way was looked for, how it ends, and whether it was looked for a second time.
    began: Vec3,
    arrival: Arrival,
    is_retry: bool,
    /// Velocity over the ground that the hero gives itself, and the one that blows give it.
    pace: Vec3,
    shove: Vec3,
    press: Press,
    held: f32,
    /// Where in the picture the click was that set the goal, as a direction that the camera sees.
    clicked: Option<Vec3>,
    /// Highest place of the soles since they left the ground.
    highest: f32,
    /// Last place on firm ground.
    pub firm: Vec3,
    /// Seconds since the last search for a way.
    searched: f32,
    /// Seconds until the next dodge.
    rest: f32,
    /// Metres since the last step that was heard.
    stride: f32,
    /// The leap that Enter begins now.
    pub leap: Option<Flight>,
    /// The vine that was left last, and how many seconds ago.
    left_vine: Option<(usize, f32)>,
    /// Change of the velocity that a release towards the goal needed in the step before.
    need: f32,
    /// Seconds played since the last time the game was kept.
    pub seconds: f32,
}

impl Motion {
    pub fn at(feet: Vec3) -> Self {
        Self {
            mode: Mode::Foot,
            goal: None,
            by: None,
            walk: Walk::default(),
            began: feet,
            arrival: Arrival::There,
            is_retry: false,
            pace: Vec3::ZERO,
            shove: Vec3::ZERO,
            press: Press::Nothing,
            held: 0.0,
            clicked: None,
            highest: feet.y,
            firm: feet,
            searched: 0.0,
            rest: 0.0,
            stride: 0.0,
            leap: None,
            left_vine: None,
            need: f32::MAX,
            seconds: 0.0,
        }
    }

    pub fn holds_vine(&self) -> bool {
        matches!(self.mode, Mode::Swing { .. } | Mode::Climb { .. })
    }

    /// Whether the hero has let go of this vine during the last seconds.
    pub fn has_just_left(&self, vine: usize, seconds: f32) -> bool {
        self.left_vine
            .is_some_and(|(left, since)| left == vine && since < seconds)
    }

    /// Where a click sends the hero, for the mark on the ground.
    pub fn destination(&self) -> Option<Vec3> {
        match self.goal? {
            // On foot he ends beside whatever stands there.
            Goal::Place(place) if self.by.is_none() => self.walk.end().or(Some(place)),
            Goal::Place(place) | Goal::Down(place) => Some(place),
            Goal::Vine(_) => None,
        }
    }

    /// The vine that the hero gets next into his hands: the one to which he flies or runs.
    fn next_vine(&self) -> Option<usize> {
        match self.mode {
            Mode::Flight { vine: Some(vine), .. } => Some(vine),
            _ => self.by,
        }
    }

    fn vine(&self) -> Option<usize> {
        match self.mode {
            Mode::Swing { vine, .. } | Mode::Climb { vine, .. } => Some(vine),
            _ => None,
        }
    }

    fn way(&self, climbing: f32) -> Way {
        match self.mode {
            Mode::Foot | Mode::Flight { .. } => Way::Free,
            Mode::Swing { vine, .. } => Way::Vine(vine),
            Mode::Climb { vine, .. } => Way::Climb(vine, climbing),
            Mode::Rush { .. } => Way::Dash,
        }
    }
}

#[cfg(test)]
impl std::fmt::Display for Motion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self {
            mode, goal, by, walk, ..
        } = self;
        write!(f, "{mode:?} to {goal:?} by {by:?} along {:?}", walk.route)
    }
}

/// What the movement tells the others.
#[derive(SystemParam)]
pub struct Out<'w> {
    sounds: MessageWriter<'w, PlaySound>,
    bursts: MessageWriter<'w, Burst>,
    shakes: MessageWriter<'w, Shake>,
    strikes: MessageWriter<'w, Strike>,
}

impl Out<'_> {
    fn sound(&mut self, sound: Sound, at: Vec3) {
        self.sounds.write(PlaySound { sound, at: Some(at) });
    }

    fn burst(&mut self, effect: Effect, at: Vec3, toward: Vec3) {
        self.bursts.write(Burst { effect, at, toward });
    }
}

pub fn advance(
    intent: Res<Intent>,
    action: Res<MainAction>,
    game: Option<Res<Game>>,
    target: Res<Target>,
    realm: Res<Realm>,
    mut vines: ResMut<Vines>,
    mut ropes: ResMut<Ropes>,
    mut paths: ResMut<Paths>,
    mut nearby: Local<Nearby>,
    mut dashes: MessageReader<Dash>,
    mut wounds: MessageReader<Wound>,
    mut out: Out,
    mut heroes: Query<(Entity, &mut Body, &mut Motion, &mut Way, &mut Act, &mut Conditions), With<Hero>>,
    enemies: Query<(Entity, &Body), (With<Enemy>, Without<Hero>)>,
    cameras: Query<&Transform, With<MainCamera>>,
) {
    let (Some(game), Ok((hero, mut body, mut motion, mut way, mut act, mut conditions))) = (game, heroes.single_mut())
    else {
        ropes.sway(&mut vines, None);
        return;
    };
    // First the vines, so that a planned leap meets them where it expects them.
    ropes.sway(&mut vines, motion.vine());
    let tuning = tuning();
    let is_busy = matches!(act.deed, Some(Deed::Windup | Deed::Attack(_) | Deed::Cast(_)));
    let mut step = Step {
        tuning,
        help: tuning.help(game.0.difficulty),
        radius: ts_rules::trial(game.0.difficulty).catch_radius,
        vigour: conditions.pace() * if is_busy { tuning.run.busy } else { 1.0 },
        facing: (target.0.filter(|_| is_busy))
            .and_then(|target| enemies.get(target).ok())
            .map(|(_, enemy)| enemy.mover.feet - body.mover.feet),
        intent: &intent,
        eye: cameras.single().ok().map(|camera| camera.rotation),
        solids: &realm.solids,
        vines: &mut vines,
        ropes: &mut ropes,
        ways: &mut paths.0,
        nearby: &mut nearby,
        body: &mut body,
        motion: &mut motion,
        out: &mut out,
        hero,
    };
    step.pass_time();
    for dash in dashes.read() {
        let seconds = dash.seconds.max(STEP_SECONDS);
        step.rush(flat(dash.way) / seconds, seconds, false);
    }
    for wound in wounds.read().filter(|wound| wound.strike.to == hero) {
        step.take_push(wound.strike.push);
    }
    step.listen(&enemies);
    if conditions.stunned <= 0.0 {
        if intent.main {
            match *action {
                MainAction::LetGo => step.let_go(),
                MainAction::Grab(vine) => step.grab(vine),
                _ => {}
            }
        }
        if intent.dodge && step.dodge() {
            act.begin(Deed::Dodge, tuning.dodge.seconds);
            conditions.untouchable = conditions.untouchable.max(tuning.dodge.untouchable);
        }
    }
    let climbing = step.go();
    let next = motion.way(climbing);
    way.set_if_neq(next);
}

/// One step of the hero and everything it needs.
struct Step<'a, 'w> {
    tuning: &'static Tuning,
    help: &'static Help,
    /// How close to a vine a flying hero catches it.
    radius: f32,
    /// Share of the usual speed.
    vigour: f32,
    /// Way to the enemy that the hero strikes at.
    facing: Option<Vec3>,
    intent: &'a Intent,
    /// How the camera is turned, by which the pointer was read.
    eye: Option<Quat>,
    solids: &'a Solids,
    vines: &'a mut Vines,
    ropes: &'a mut Ropes,
    ways: &'a mut Ways,
    nearby: &'a mut Nearby,
    body: &'a mut Body,
    motion: &'a mut Motion,
    out: &'a mut Out<'w>,
    hero: Entity,
}

/// A button that is held longer than this makes the hero follow the pointer.
const HOLD: f32 = 0.22;
/// Only who has held it longer than this wants him to stop when it is let go. On a trackpad many a click is slow.
const SLOW_CLICK: f32 = 0.5;
/// How the hero is grabbed by the arc of a planned leap: distance of the hands to the vine.
const EXACT: f32 = 0.35;

impl Step<'_, '_> {
    fn soles(&self) -> Vec3 {
        self.body.mover.feet
    }

    fn hands(&self) -> Vec3 {
        self.soles() + Vec3::Y * self.tuning.swing.hands
    }

    fn is_on_ground(&self) -> bool {
        self.body.mover.ground.is_some()
    }

    /// Whether he can run now.
    fn is_on_foot(&self) -> bool {
        self.motion.mode == Mode::Foot && self.is_on_ground()
    }

    /// Direction from the keys W, A, S and D.
    fn keys(&self) -> Option<Vec3> {
        let go = flat(self.intent.go);
        (go.length_squared() > 0.01).then(|| go.clamp_length_max(1.0))
    }

    fn pass_time(&mut self) {
        let motion = &mut *self.motion;
        motion.seconds += STEP_SECONDS;
        motion.rest -= STEP_SECONDS;
        motion.searched += STEP_SECONDS;
        if let Some((_, since)) = &mut motion.left_vine {
            *since += STEP_SECONDS;
        }
        motion.shove -= motion.shove.clamp_length_max(20.0 * STEP_SECONDS);
    }

    // ---- What the player asks for ----

    fn listen(&mut self, enemies: &Query<(Entity, &Body), (With<Enemy>, Without<Hero>)>) {
        let intent = self.intent;
        if !intent.click && !intent.is_held {
            // Whoever ran after the pointer stops where the button is let go.
            let has_followed = self.motion.press == Press::Following && self.motion.held > SLOW_CLICK;
            if has_followed && matches!(self.motion.goal, Some(Goal::Place(_))) {
                self.give_up();
            }
            (self.motion.held, self.motion.press) = (0.0, Press::Nothing);
            return;
        }
        let Some(ray) = intent.pointer else { return };
        // The picture moves on while the hero leaps, swings and climbs. As long as the pointer rests in it, the player still means
        // what he clicked, however often he repeats it.
        let is_the_same = self.goes_over_vines() && self.rests_since_click(ray);
        if intent.click {
            (self.motion.held, self.motion.press) = (0.0, Press::Nothing);
            let shown = pointer::place(ray, self.solids, self.nearby);
            // The vine that he gets next in any case only hangs in front of a platform, unless it is all that he wants.
            let passed = self
                .motion
                .next_vine()
                .filter(|vine| self.motion.goal != Some(Goal::Vine(*vine)) && self.platform_at(shown.place).is_some());
            let (vines, ropes, hands, held) = (&*self.vines, &*self.ropes, self.hands(), self.motion.vine());
            let (rise, soles) = (self.highest_leap(), self.soles());
            let (motion, clear) = (&*self.motion, self.tuning.catch.clear);
            let ease = |index: usize| {
                let (vine, way) = (vines.0[index], ropes.0[index].tip - hands);
                let is_out_of_reach = held == Some(index) || flat(way).length() > 40.0;
                // It swings past the hero while he clicks on something else.
                let is_left = motion.has_just_left(index, clear);
                if is_out_of_reach || is_left || passed == Some(index) {
                    0.0
                } else if !vine.is_ladder {
                    // On foot only a leap leads there.
                    f32::from(u8::from(held.is_some() || (-8.0..rise).contains(&way.y)))
                } else if soles.y > vine.tip.y + 2.0 {
                    // The upper end of a ladder stands where the hero walks. Only a click right on it leads down.
                    0.3
                } else {
                    1.0
                }
            };
            match pointer::look(ray, self.solids, self.nearby, enemies, vines, ease) {
                Spot::Enemy => return,
                _ if is_the_same => {
                    if !matches!(self.motion.goal, Some(Goal::Vine(_))) {
                        self.motion.press = Press::Ground;
                    }
                    return;
                }
                Spot::Vine(vine) => self.set_goal(Goal::Vine(vine)),
                Spot::Place(_) => {
                    self.motion.press = Press::Ground;
                    self.go_to(ray, shown);
                }
            }
            self.motion.clicked = self.in_picture(ray);
        } else if self.motion.press != Press::Nothing {
            self.motion.held += STEP_SECONDS;
            // On the way over a vine a slow click stays one, because the picture has moved on before it ends.
            let is_running = self.is_on_foot() && self.motion.by.is_none();
            if !is_the_same && self.motion.held > if is_running { HOLD } else { SLOW_CLICK } {
                self.follow_pointer(ray);
            }
        }
    }

    /// Direction of a ray as the camera sees it. It is the same as long as the pointer rests in the picture.
    fn in_picture(&self, ray: Ray3d) -> Option<Vec3> {
        Some(self.eye?.inverse() * *ray.direction)
    }

    /// Whether the pointer still rests where it was in the picture at the click that set the goal.
    fn rests_since_click(&self, ray: Ray3d) -> bool {
        /// Fingers never rest completely: about 20 pixels of a large screen.
        const STILL: f32 = 0.02;
        let clicked = self.motion.clicked.zip(self.in_picture(ray));
        clicked.is_some_and(|(before, now)| before.distance(now) < STILL)
    }

    /// Whether the hero is on his way to a vine or to a platform behind one, or climbs to where he goes.
    fn goes_over_vines(&self) -> bool {
        let is_climbing = matches!(self.motion.mode, Mode::Climb { .. });
        match self.motion.goal {
            None => false,
            Some(Goal::Vine(_)) => true,
            Some(_) if is_climbing || self.motion.by.is_some() => true,
            Some(Goal::Place(place) | Goal::Down(place)) => !self.is_on_foot() && self.platform_at(place).is_some(),
        }
    }

    /// To the place that the pointer shows. On a vine that he climbs the pointer may also show only where that leads: up.
    fn go_to(&mut self, ray: Ray3d, shown: Shown) {
        if let Mode::Climb { vine, up, .. } = self.motion.mode
            && (shown.met == Met::Sky || self.platform_at(shown.place).is_none())
            && let Some(height) = pointer::height_on(vine, ray, shown, self.solids, self.vines)
            && height > self.soles().y
        {
            // Who climbs up already stays on his way, and so does everybody if the pointer rests on the hero himself.
            if height > self.hands().y && (up < 0.0 || self.motion.goal.is_none()) {
                self.motion.goal = Some(Goal::Vine(vine));
                self.turn_on_vine(true);
            }
            return;
        }
        self.set_goal(Goal::Place(shown.place));
    }

    /// The hero sets out at once if he can. In the air and on a vine he remembers the goal and goes on from where that ends.
    fn set_goal(&mut self, goal: Goal) {
        /// Slower than this he stands, in metres per second.
        const STANDS: f32 = 0.5;
        let gets_down = matches!(self.motion.goal, Some(Goal::Down(_))) || self.motion.pace.length() < STANDS;
        self.motion.goal = Some(goal);
        self.motion.is_retry = false;
        self.begin_anew();
        if let Mode::Climb { line, low, high, .. } = self.motion.mode {
            let is_up = self.begins_above(goal, line.with_y(low), line.with_y(high));
            return self.turn_on_vine(is_up);
        }
        if !self.is_on_foot() {
            return;
        }
        self.plan();
        if let Goal::Place(place) = goal
            && self.motion.by.is_none()
            && gets_down
            && self.is_at_the_rim(place)
        {
            // Whoever stands at the rim of a platform already and clicks on the ground below wants to get down. On the way to the
            // rim the same click once more only leads there.
            self.motion.goal = Some(Goal::Down(place));
        }
    }

    /// Looks for the way to the goal: on foot, or else to the vine that leads on.
    fn plan(&mut self) {
        self.motion.by = None;
        self.find_way();
        if let Some(Goal::Place(place)) = self.motion.goal
            && self.motion.arrival == Arrival::Near
            && let Some(vine) = self.vine_to(self.soles(), place)
        {
            self.motion.by = Some(vine);
            self.find_way();
        }
    }

    /// The way that was planned does not count any longer, because the hero gets on differently. The goal stays.
    fn begin_anew(&mut self) {
        self.motion.by = None;
        self.motion.need = f32::MAX;
        self.motion.walk.clear();
    }

    /// Whether the way to a goal leads over the upper end of the vine that the hero climbs, and not over the lower one.
    fn begins_above(&self, goal: Goal, low: Vec3, high: Vec3) -> bool {
        match goal {
            Goal::Place(place) | Goal::Down(place) => self.platform_at(place).is_some_and(|floor| {
                let is_next = self.is_beside(&floor, high) || self.vine_to(high, place).is_some();
                // A platform to which no vine leads from either end: nearer to the higher one, unless it lies below the hero
                let is_higher = floor.center.y > self.soles().y && self.vine_to(low, place).is_none();
                is_next || is_higher
            }),
            // Too high for a leap from the ground
            Goal::Vine(vine) => self.ropes.0[vine].tip.y > low.y + self.tuning.swing.hands + self.highest_leap(),
        }
    }

    /// Whether a vine that ends at this place leads onto the platform.
    fn is_beside(&self, floor: &Floor, end: Vec3) -> bool {
        (floor.center.y - end.y).abs() < 0.01 && flat(floor.center - end).length() < floor.radius + 1.0
    }

    fn turn_on_vine(&mut self, is_up: bool) {
        if let Mode::Climb { up, .. } = &mut self.motion.mode {
            *up = if is_up { 1.0 } else { -1.0 };
        }
    }

    /// How far the hands come up in a leap.
    fn highest_leap(&self) -> f32 {
        self.tuning.leap.rise * self.tuning.leap.rise / (2.0 * self.tuning.gravity)
    }

    /// The vine that leads from somewhere to a platform where nobody gets on foot: one that is climbed along its trunk, or one that
    /// hangs in between.
    fn vine_to(&self, soles: Vec3, place: Vec3) -> Option<usize> {
        let floor = self.platform_at(place)?;
        let own = self.platform_at(soles);
        let ways = self.vines.0.iter().enumerate().filter_map(|(index, vine)| {
            let end = vine.anchor - Vec3::Y * vine.length;
            let gap = (flat(end - floor.center).length() - floor.radius).max(0.0);
            let way = flat(end - soles).length();
            let is_good = if vine.is_ladder {
                let leads_up = soles.y < floor.center.y - 1.0 && end.y < soles.y + self.tuning.swing.hands + 1.0;
                leads_up && gap < 1.5 && (-1.0..5.0).contains(&(vine.anchor.y - floor.center.y))
            } else {
                let is_between = flat(end - floor.center).length() < flat(soles - floor.center).length();
                let reach = self.tuning.leap.reach;
                // On a platform the leap begins at its rim, however wide it is.
                let is_in_reach = match own {
                    Some(own) => flat(end - own.center).length() - own.radius < reach,
                    None => way < 2.0 * reach,
                };
                is_between && is_in_reach && gap < reach + 1.0 && (-6.0..4.0).contains(&(end.y - soles.y))
            };
            is_good.then_some((index, gap + way))
        });
        ways.min_by(|one, other| one.1.total_cmp(&other.1)).map(|way| way.0)
    }

    /// Whether nobody gets closer on foot to a place that lies below.
    fn is_at_the_rim(&self, place: Vec3) -> bool {
        let end = self.motion.walk.end().unwrap_or(self.soles());
        self.motion.arrival == Arrival::Near
            && flat(end - self.soles()).length() < 0.6
            && place.y < self.soles().y - 1.0
    }

    /// The button is held: the goal moves with the pointer.
    fn follow_pointer(&mut self, ray: Ray3d) {
        /// As long as the pointer moves less than this, the way there stays the same.
        const SAME: f32 = 0.6;
        let shown = pointer::place(ray, self.solids, self.nearby);
        let is_on_foot = self.is_on_foot();
        // Still the platform to which the hero is on his way
        if let Some(Goal::Place(known)) = self.motion.goal
            && (self.motion.by.is_some() || !is_on_foot)
            && self.is_same_platform(known, shown.place)
        {
            return;
        }
        self.motion.press = Press::Following;
        if !is_on_foot {
            return self.go_to(ray, shown);
        }
        if self.motion.by.is_some() {
            self.give_up();
        }
        let soles = self.soles();
        // Whoever follows the pointer wants to get on. A trunk only hides where to, and the way leads around it. A slow click still
        // means its foot.
        let is_hidden = matches!(shown.met, Met::Trunk(_)) && self.motion.held > SLOW_CLICK;
        let place = if is_hidden {
            let place = pointer::behind_trunks(ray, self.solids, soles);
            self.ways.beyond(self.solids, place, *ray.direction)
        } else {
            shown.place
        };
        if flat(place - soles).length() < 0.5 && (place.y - soles.y).abs() < 1.0 {
            return self.give_up();
        }
        let known = match self.motion.goal {
            Some(Goal::Down(_)) => return self.motion.goal = Some(Goal::Down(place)),
            Some(Goal::Place(known)) if self.motion.walk.end().is_some() => Some(known),
            _ => None,
        };
        if self.ways.is_clear(self.solids, soles, place) {
            self.motion.walk.clear();
            self.motion.walk.route.push(place);
            self.motion.arrival = Arrival::There;
            self.motion.goal = Some(Goal::Place(place));
        } else if known.is_none_or(|known| known.distance(place) > SAME) {
            // A search takes its time, and nobody notices that the hero looks around the trunks only eight times a second.
            if self.motion.searched < 0.12 {
                return;
            }
            self.motion.goal = Some(Goal::Place(place));
            self.find_way();
        } else if !is_hidden && self.motion.walk.idle() > 0.4 && self.is_at_the_rim(place) {
            self.motion.goal = Some(Goal::Down(place));
        }
    }

    /// Wants to go nowhere any longer.
    fn give_up(&mut self) {
        (self.motion.goal, self.motion.by) = (None, None);
    }

    /// The hero hangs on a vine, or has got to the end of one that he climbed. Whoever wanted more than that goes on from here.
    fn arrive_at(&mut self, vine: usize) {
        if self.motion.goal == Some(Goal::Vine(vine)) {
            self.motion.goal = None;
        }
        self.begin_anew();
    }

    /// Where the way on foot has to lead: to the goal, or to a vine.
    fn aim(&self) -> Option<Vec3> {
        let vine = match (self.motion.goal?, self.motion.by) {
            (Goal::Vine(vine), _) | (_, Some(vine)) => vine,
            (Goal::Place(place) | Goal::Down(place), None) => return Some(place),
        };
        // Below its end, on the level where the hero is.
        Some(self.ropes.0[vine].tip.with_y(self.soles().y))
    }

    fn find_way(&mut self) {
        let Some(aim) = self.aim() else { return };
        let soles = self.soles();
        self.motion.arrival = self.ways.find(self.solids, soles, aim, &mut self.motion.walk.route);
        self.motion.walk.begin();
        self.motion.began = soles;
        self.motion.searched = 0.0;
    }

    /// Enter means this vine.
    fn grab(&mut self, vine: usize) {
        if let Mode::Flight {
            vine: Some(next), grip, ..
        } = self.motion.mode
            && next == vine
            && grip < self.radius
        {
            // The flight leads there already. Whoever cannot wait gets hold of it as soon as it is within reach.
            if self.distance_to(vine) <= self.radius {
                self.hold(vine);
            }
            return;
        }
        let is_on_his_way = self.motion.by == Some(vine);
        if self.vines.0[vine].is_ladder {
            if !is_on_his_way {
                self.motion.clicked = None;
                self.set_goal(Goal::Vine(vine));
            }
        } else if let Some(flight) = self.motion.leap.take() {
            if !is_on_his_way {
                self.give_up();
            }
            self.leap_to(vine, flight);
        } else {
            // Already in the air. Whoever jumped down has changed his mind, any other click still counts.
            if matches!(self.motion.goal, Some(Goal::Down(_))) {
                self.give_up();
            }
            self.motion.mode = Mode::Flight {
                left: (self.tuning.catch.early / STEP_SECONDS) as u32 + 6,
                vine: Some(vine),
                grip: self.radius,
            };
        }
    }

    /// From the hands to the part of a vine that can be caught.
    fn distance_to(&self, vine: usize) -> f32 {
        distance_to_grip(&self.ropes.0[vine], self.hands(), self.tuning.catch.grip)
    }

    fn leap_to(&mut self, vine: usize, flight: Flight) {
        self.take_off(flight.velocity);
        self.motion.mode = Mode::Flight {
            left: flight.steps,
            vine: Some(vine),
            grip: EXACT,
        };
        self.out.sound(Sound::Whoosh, self.soles());
    }

    fn take_off(&mut self, velocity: Vec3) {
        self.begin_anew();
        self.body.mover.launch(velocity);
        self.motion.highest = self.soles().y;
        self.motion.pace = Vec3::ZERO;
        self.motion.stride = 0.0;
    }

    /// Lets go of the vine with the speed of the swing. The game helps to get where the hero seems to want.
    fn let_go(&mut self) {
        let Some(vine) = self.motion.vine() else { return };
        if matches!(self.motion.mode, Mode::Climb { .. }) {
            self.leave(vine, Vec3::ZERO);
            self.motion.mode = Mode::Foot;
            return self.take_over();
        }
        let velocity = self.ropes.0[vine].velocity;
        // Where the player points or steers, or else where the swing goes.
        let wish = self.wish_on_vine(vine);
        let is_against = flat(velocity).dot(wish) < 0.0 && flat(velocity).length() > 2.0;
        let own = if flat(velocity).length() > 1.0 {
            flat(velocity)
        } else {
            self.body.forward()
        };
        let release = (!is_against && wish != Vec3::ZERO)
            .then(|| self.find_release(vine, wish))
            .flatten()
            .or_else(|| self.find_release(vine, own));
        self.leave(vine, release.map_or(velocity, |release| release.flight.velocity));
        self.take_over();
        self.motion.mode = match release {
            Some(release) => Mode::Flight {
                left: release.flight.steps,
                vine: match release.mark {
                    Mark::Vine(vine) if self.help.catches => Some(vine),
                    _ => None,
                },
                grip: EXACT,
            },
            None => Mode::Foot,
        };
    }

    /// The player decides himself how he goes on over vines and platforms. To a place on the ground he gets by letting go.
    fn take_over(&mut self) {
        let is_down = |place| self.platform_at(place).is_none();
        if !matches!(self.motion.goal, Some(Goal::Place(place) | Goal::Down(place)) if is_down(place)) {
            self.give_up();
        }
    }

    fn find_release(&mut self, held: usize, towards: Vec3) -> Option<ts_traversal::Release> {
        let (soles, gravity) = (self.soles(), self.tuning.gravity);
        let (solids, nearby, vines) = (self.solids, &mut *self.nearby, &*self.vines);
        let ropes = self.ropes.0.iter().enumerate();
        let others = ropes.filter(|(index, _)| *index != held && !vines.0[*index].is_ladder);
        release(
            soles,
            self.ropes.0[held].velocity,
            towards,
            self.help.bend,
            solids.floors(),
            others,
            self.tuning,
            |flight| is_free(solids, nearby, soles, flight, gravity),
        )
    }

    /// The hands open.
    fn leave(&mut self, vine: usize, velocity: Vec3) {
        self.take_off(velocity);
        self.motion.left_vine = Some((vine, 0.0));
        let hands = self.hands();
        self.out.sound(Sound::VineRelease, hands);
        self.out.burst(Effect::Leaves, hands, velocity * 0.2);
        if velocity.length() > 4.0 {
            self.out.sound(Sound::Whoosh, hands);
        }
    }

    /// The hands close around a vine, and the hero swings on with its momentum.
    fn hold(&mut self, vine: usize) {
        let hands = self.hands();
        let rope = &mut self.ropes.0[vine];
        rope.take_hold(self.body.mover.velocity);
        self.motion.mode = Mode::Swing {
            vine,
            slack: hands - rope.tip,
        };
        self.arrive_at(vine);
        self.motion.highest = self.soles().y;
        self.out.sound(Sound::VineGrab, hands);
        self.out.burst(Effect::Leaves, hands, Vec3::NEG_Y);
    }

    /// Begins a roll, if the hero can.
    fn dodge(&mut self) -> bool {
        let dodge = &self.tuning.dodge;
        if self.motion.mode != Mode::Foot || !self.is_on_ground() || self.motion.rest > 0.0 {
            return false;
        }
        let running = Some(self.motion.pace).filter(|pace| pace.length() > 1.0);
        let way = match (self.keys().or(running), self.intent.pointer) {
            (Some(way), _) => way,
            (None, Some(ray)) => {
                let shown = pointer::place(ray, self.solids, self.nearby);
                let way = flat(shown.place - self.soles());
                if way.length() > 1.0 { way } else { self.body.forward() }
            }
            (None, None) => self.body.forward(),
        };
        self.rush(
            way.normalize_or(self.body.forward()) * dodge.length / dodge.seconds,
            dodge.seconds,
            true,
        );
        self.motion.rest = dodge.seconds + dodge.pause;
        self.out.sound(Sound::Whoosh, self.soles());
        true
    }

    fn rush(&mut self, way: Vec3, seconds: f32, is_dodge: bool) {
        if let Some(vine) = self.motion.vine() {
            self.leave(vine, Vec3::ZERO);
        }
        self.motion.mode = Mode::Rush {
            way,
            left: seconds,
            seconds,
            is_dodge,
        };
        // The way to a goal goes on from where the rush ends.
        self.begin_anew();
    }

    fn take_push(&mut self, push: Vec3) {
        match self.motion.mode {
            Mode::Swing { vine, .. } => {
                let rope = &mut self.ropes.0[vine];
                rope.take_hold(rope.velocity + push);
            }
            Mode::Climb { .. } => {}
            _ if !self.is_on_ground() => self.body.mover.velocity += push,
            // Strong enough to lose the ground under the feet.
            _ if push.y > 3.0 => {
                self.take_off(self.motion.pace + push);
                self.motion.mode = Mode::Foot;
            }
            _ => self.motion.shove += flat(push),
        }
    }

    // ---- What happens ----

    /// Moves the hero. Returns the speed of climbing.
    fn go(&mut self) -> f32 {
        let mut climbing = 0.0;
        match self.motion.mode {
            Mode::Foot if self.is_on_ground() => self.run(),
            Mode::Foot => self.fall(),
            Mode::Flight { left, vine, grip } => self.fly(left, vine, grip),
            Mode::Swing { vine, slack } => self.swing(vine, slack),
            Mode::Climb {
                vine,
                line,
                low,
                high,
                up,
            } => climbing = self.climb(vine, line, low, high, up),
            Mode::Rush {
                way,
                left,
                seconds,
                is_dodge,
            } => self.rush_on(way, left, seconds, is_dodge),
        }
        self.stay_in_the_world();
        if let Some(facing) = self.facing {
            self.turn_to(facing);
        }
        climbing
    }

    fn turn_to(&mut self, direction: Vec3) {
        self.body.turn_to(direction, self.tuning.run.turn * STEP_SECONDS);
    }

    fn run(&mut self) {
        let run = &self.tuning.run;
        let top = run.speed * self.vigour;
        let wish = match self.keys() {
            Some(go) => {
                self.give_up();
                go * top
            }
            None => self.follow_way(top),
        };
        // The leap to a vine has begun.
        if self.motion.mode != Mode::Foot {
            return self.go_on();
        }
        let is_slower = wish.length_squared() < self.motion.pace.length_squared();
        let most = STEP_SECONDS * if is_slower { run.stop } else { run.start };
        self.motion.pace += (wish - self.motion.pace).clamp_length_max(most);
        let before = self.soles();
        self.body
            .mover
            .walk(self.solids, self.nearby, self.motion.pace + self.motion.shove);
        if self.motion.pace.length_squared() > 0.09 {
            self.turn_to(self.motion.pace);
        }
        if self.is_on_ground() {
            self.motion.firm = self.soles();
            self.motion.highest = self.soles().y;
            self.motion.stride += flat(self.soles() - before).length();
            if self.motion.stride > run.stride {
                self.motion.stride = 0.0;
                self.out.sound(Sound::Step, self.soles());
            }
        }
    }

    /// The first step of a new mode, in the same step in which it was decided.
    fn go_on(&mut self) {
        match self.motion.mode {
            Mode::Flight { left, vine, grip } => self.fly(left, vine, grip),
            Mode::Climb {
                vine,
                line,
                low,
                high,
                up,
            } => {
                self.climb(vine, line, low, high, up);
            }
            _ => {}
        }
    }

    /// Velocity along the way to the goal, so that the hero ends exactly there. Begins a leap or a climb where the way leads to a
    /// vine.
    fn follow_way(&mut self, top: f32) -> Vec3 {
        /// Closer than this is there.
        const THERE: f32 = 0.02;
        /// Without any progress for this long something is in the way.
        const PATIENCE: f32 = 0.5;
        let soles = self.soles();
        match self.motion.goal {
            None => return Vec3::ZERO,
            Some(Goal::Down(place)) if place.y < soles.y - 1.0 => {
                return flat(place - soles).normalize_or(self.body.forward()) * top;
            }
            // Down there: on from here on foot.
            Some(Goal::Down(place)) => self.set_goal(Goal::Place(place)),
            Some(Goal::Vine(_) | Goal::Place(_)) => {}
        }
        if self.motion.walk.end().is_none() {
            self.plan();
        }
        let vine = match self.motion.goal {
            Some(Goal::Vine(vine)) => Some(vine),
            _ => self.motion.by,
        };
        if vine.is_some_and(|vine| self.reach_for(vine)) {
            return Vec3::ZERO;
        }
        let Some((way, left)) = self.motion.walk.ahead(soles) else {
            self.give_up();
            return Vec3::ZERO;
        };
        let is_stuck = self.motion.walk.idle() > PATIENCE;
        if left > THERE && !is_stuck {
            let brake = (1.4 * self.tuning.run.stop * left).sqrt();
            return way.normalize_or_zero() * top.min(brake).min(left / STEP_SECONDS);
        }
        // A long way is found in pieces, and a blocked one is looked for once more.
        let has_got_on = flat(self.motion.began - soles).length() > 10.0;
        let is_far =
            self.motion.arrival == Arrival::Near && self.aim().is_some_and(|aim| flat(aim - soles).length() > 2.0);
        if (is_far && has_got_on) || (is_stuck && !self.motion.is_retry && left > 0.3) {
            self.motion.is_retry = is_stuck;
            self.find_way();
        } else {
            self.give_up();
        }
        Vec3::ZERO
    }

    /// Leaps to a vine or begins to climb it as soon as it is in reach. Returns whether that has happened.
    fn reach_for(&mut self, vine: usize) -> bool {
        /// A leap over this distance looks best. Farther ones begin only where the way ends.
        const COMFORTABLE: f32 = 6.0;
        /// From here the hero takes hold of a vine that it climbs.
        const BESIDE: f32 = 1.0;
        let (soles, hands) = (self.soles(), self.hands());
        let end = self.motion.walk.end();
        let is_at_end = end.is_some_and(|end| flat(end - soles).length() < 0.3);
        let way = flat(self.ropes.0[vine].tip - soles);
        if self.vines.0[vine].is_ladder {
            if way.length() < BESIDE || (is_at_end && way.length() < 2.0) {
                self.begin_climb(vine);
                return true;
            }
            return false;
        }
        if way.length() > COMFORTABLE && !is_at_end {
            return false;
        }
        match leap(hands, &self.ropes.0[vine], self.tuning) {
            Some(flight) if is_free(self.solids, self.nearby, soles, flight, self.tuning.gravity) => {
                self.leap_to(vine, flight);
                true
            }
            _ => false,
        }
    }

    /// In the air without a plan. The hero can steer a little.
    fn fall(&mut self) {
        let wish = match (self.keys(), self.motion.goal) {
            (Some(go), _) => go * self.tuning.run.speed * self.vigour,
            (None, Some(Goal::Down(place))) => flat(place - self.soles()).clamp_length_max(self.tuning.run.speed),
            _ => Vec3::ZERO,
        };
        let velocity = self.body.mover.velocity;
        self.body.mover.walk(self.solids, self.nearby, wish);
        self.touch_down(velocity);
        if !self.is_on_ground() {
            self.pull_up(if wish == Vec3::ZERO { flat(velocity) } else { wish });
        }
    }

    /// Comes down on the ground, if there is some.
    fn touch_down(&mut self, velocity: Vec3) {
        let soles = self.soles();
        self.motion.highest = self.motion.highest.max(soles.y);
        if !self.is_on_ground() {
            if flat(velocity).length() > 1.0 {
                self.turn_to(velocity);
            }
            return;
        }
        let fall = self.motion.highest - soles.y;
        if fall > 1.0 {
            self.begin_anew();
        }
        self.motion.mode = Mode::Foot;
        self.motion.highest = soles.y;
        self.motion.firm = soles;
        // A landing keeps the momentum over the ground, and running takes over from there.
        self.motion.pace = flat(velocity).clamp_length_max(self.tuning.run.speed);
        self.motion.stride = 0.0;
        if fall > 0.4 {
            self.out.sound(Sound::Land, soles);
            self.out
                .burst(Effect::Dust, soles, Vec3::Y * (0.3 + 0.15 * fall).min(1.5));
        }
        if fall > 3.0 {
            self.out.shakes.write(Shake((0.05 * fall).min(0.6)));
        }
        let limits = &self.tuning.fall;
        if fall > limits.free {
            self.out.strikes.write(Strike {
                to: self.hero,
                by: None,
                damage: (fall - limits.free) * limits.damage,
                harm: Harm::Fall,
                at: soles,
                push: Vec3::ZERO,
                stun: 0.0,
            });
        }
    }

    /// Who comes a little short of a platform pulls itself up.
    fn pull_up(&mut self, towards: Vec3) {
        let (soles, velocity) = (self.soles(), self.body.mover.velocity);
        let gravity = self.tuning.gravity;
        if let Some(flight) = ledge(soles, velocity, towards, self.solids.floors(), self.help.ledge, gravity)
            && is_free(self.solids, self.nearby, soles, flight, gravity)
        {
            self.take_off(flight.velocity);
            self.motion.mode = Mode::Flight {
                left: flight.steps,
                vine: None,
                grip: 0.0,
            };
            self.out.sound(Sound::VineGrab, soles);
        }
    }

    fn fly(&mut self, left: u32, vine: Option<usize>, grip: f32) {
        let velocity = self.body.mover.velocity;
        self.body.mover.walk(self.solids, self.nearby, Vec3::ZERO);
        self.motion.mode = match left {
            0 => Mode::Foot,
            _ => Mode::Flight {
                left: left - 1,
                vine,
                grip,
            },
        };
        if let Some(vine) = vine {
            let distance = self.distance_to(vine);
            if distance <= grip || (left <= 1 && distance <= self.radius) {
                return self.hold(vine);
            }
        }
        self.touch_down(velocity);
        // The arc is over, or something was in the way.
        if !self.is_on_ground() && left == 0 {
            self.pull_up(flat(velocity));
        }
    }

    /// Where the hero wants to swing: by the keys, to its goal, or to where the pointer shows. Seen from the anchor, so that it
    /// stays the same during the whole swing.
    fn wish_on_vine(&mut self, vine: usize) -> Vec3 {
        /// Closer to the vine than this the pointer means nothing.
        const NEAR: f32 = 1.5;
        if let Some(go) = self.keys() {
            return go;
        }
        let place = match (self.motion.goal, self.intent.pointer) {
            (Some(Goal::Vine(other)), _) => self.ropes.0[other].tip,
            (Some(Goal::Place(place) | Goal::Down(place)), _) => place,
            (None, Some(ray)) => pointer::place(ray, self.solids, self.nearby).place,
            (None, None) => return Vec3::ZERO,
        };
        let way = flat(place - self.ropes.0[vine].anchor);
        if way.length() > NEAR {
            way.normalize()
        } else {
            Vec3::ZERO
        }
    }

    fn swing(&mut self, vine: usize, slack: Vec3) {
        /// The hero as a ball around its hips: height above the soles and radius. The legs give way.
        const HIPS: f32 = 1.05;
        const WIDTH: f32 = 0.42;
        /// Share of the speed that comes back from a trunk.
        const BOUNCE: f32 = 0.3;
        let (gravity, tuning) = (self.tuning.gravity, &self.tuning.swing);
        let wish = self.wish_on_vine(vine);
        if self.lets_go_for_goal(vine) {
            return self.go_on();
        }
        let hold = Vec3::Y * tuning.hands;
        let rope = &mut self.ropes.0[vine];
        let rose = rope.velocity.y;
        rope.step(gravity, push_towards(rope, wish * self.vigour, gravity, tuning));
        let slack = slack - slack.clamp_length_max(tuning.slide * STEP_SECONDS);
        let from = self.body.mover.feet + Vec3::Y * HIPS;
        let path = rope.tip + slack - hold + Vec3::Y * HIPS - from;
        if let Some(hit) = self.solids.cast(self.nearby, from, path, WIDTH) {
            let stopped = from + path * hit.time - Vec3::Y * HIPS + hold - slack;
            let into = rope.velocity.dot(hit.normal).min(0.0);
            rope.move_to(stopped, rope.velocity - hit.normal * (into * (1.0 + BOUNCE)));
        }
        let (tip, velocity) = (rope.tip, rope.velocity);
        let mover = &mut self.body.mover;
        (mover.feet, mover.velocity, mover.ground) = (tip + slack - hold, velocity, None);
        self.vines.0[vine].tip = tip;
        self.motion.mode = Mode::Swing { vine, slack };
        self.motion.highest = self.soles().y;
        // Through the lowest point with a rush of air.
        if rose < 0.0 && velocity.y >= 0.0 && velocity.length() > 5.0 {
            self.out.sound(Sound::Whoosh, tip);
        }
        if wish != Vec3::ZERO {
            self.turn_to(wish);
        } else if flat(velocity).length() > 3.0 && flat(velocity).dot(self.body.forward()) > 0.0 {
            self.turn_to(velocity);
        }
        // A vine that hangs low: the feet touch the ground.
        let soles = self.soles();
        if soles.y < self.solids.ground(soles.x, soles.z) + 0.02 {
            self.leave(vine, flat(velocity));
            self.body.mover.feet.y = self.solids.ground(soles.x, soles.z) + 0.05;
            self.motion.mode = Mode::Foot;
        }
    }

    /// Somebody clicked on a platform or another vine: lets go in the best moment to get there. Returns whether that was now.
    fn lets_go_for_goal(&mut self, held: usize) -> bool {
        /// So little help is not worth waiting for a better moment.
        const LITTLE: f32 = 0.7;
        /// Where to land on a platform, as the hero sees it: near, to the sides, and not at the trunk in the middle.
        const PLACES: [(f32, f32); 5] = [(0.7, 0.0), (0.5, 0.5), (0.5, -0.5), (0.0, 0.7), (0.0, -0.7)];
        const SHORTEST: u32 = 15;
        const LONGEST: u32 = 110;
        let (soles, hands, gravity) = (self.soles(), self.hands(), self.tuning.gravity);
        let velocity = self.ropes.0[held].velocity;
        let most = self.help.bend.max(2.0);
        let mut best: Option<(Flight, f32)> = None;
        let mut offer = |step: &mut Self, found: Option<(Flight, f32)>| {
            let Some((flight, change)) = found else { return };
            let is_better = change < most && best.is_none_or(|(_, least)| change < least);
            if is_better && is_free(step.solids, step.nearby, soles, flight, gravity) {
                best = Some((flight, change));
            }
        };
        let caught = match self.motion.goal {
            Some(Goal::Vine(vine)) if !self.vines.0[vine].is_ladder => {
                let mut rope = self.ropes.0[vine];
                let mut passed = 0;
                let tuning = self.tuning;
                let tip = |steps| {
                    while passed < steps {
                        rope.sway(gravity, &tuning.swing);
                        passed += 1;
                    }
                    rope.tip
                };
                offer(self, bend(hands, velocity, gravity, SHORTEST..=LONGEST, tip));
                Some(vine)
            }
            Some(Goal::Place(place)) => {
                let Some(floor) = self.platform_at(place) else {
                    return false;
                };
                let up = (floor.center.y - soles.y).max(0.0);
                let shortest = ((1.15 * (2.0 * up / gravity).sqrt() + 0.1) / STEP_SECONDS) as u32;
                let near = flat(soles - floor.center).normalize_or(Vec3::Z) * floor.radius;
                let aside = Vec3::new(near.z, 0.0, -near.x);
                let places = PLACES.map(|(ahead, side)| floor.center + near * ahead + aside * side);
                // Any place will do. From there the hero runs on.
                for place in places.into_iter().chain([place]) {
                    let range = shortest..=LONGEST.max(shortest);
                    offer(self, bend(soles, velocity, gravity, range, |_| place));
                }
                None
            }
            _ => return false,
        };
        let Some((flight, change)) = best else {
            self.motion.need = f32::MAX;
            return false;
        };
        let gets_worse = change > self.motion.need;
        self.motion.need = change;
        if change > LITTLE && !gets_worse {
            return false;
        }
        self.leave(held, flight.velocity);
        self.motion.mode = Mode::Flight {
            left: flight.steps,
            vine: caught,
            grip: EXACT,
        };
        true
    }

    /// The platform on which a place lies.
    fn platform_at(&self, place: Vec3) -> Option<Floor> {
        let mut floors = self.solids.floors().iter();
        let found = floors.find(|floor| {
            (floor.center.y - place.y).abs() < 0.3 && flat(floor.center - place).length() <= floor.radius
        });
        found.copied()
    }

    fn is_same_platform(&self, one: Vec3, other: Vec3) -> bool {
        let floor = self.platform_at(one);
        floor.is_some() && floor == self.platform_at(other)
    }

    /// Takes hold of a vine that leads up along a trunk. The hero climbs by itself: up from the ground, down from a platform.
    fn begin_climb(&mut self, vine: usize) {
        /// Radius of the body on its way, and its height above the soles.
        const WIDTH: f32 = 0.33;
        const MIDDLE: f32 = 0.9;
        const SIDES: [Vec3; 8] = {
            const S: f32 = std::f32::consts::FRAC_1_SQRT_2;
            [
                Vec3::X,
                Vec3::new(S, 0.0, S),
                Vec3::Z,
                Vec3::new(-S, 0.0, S),
                Vec3::NEG_X,
                Vec3::new(-S, 0.0, -S),
                Vec3::NEG_Z,
                Vec3::new(S, 0.0, -S),
            ]
        };
        let ladder = self.vines.0[vine];
        let hands = self.tuning.swing.hands;
        let soles = self.soles();
        let own = flat(soles - ladder.tip).normalize_or(-self.body.forward());
        let span = |line: Vec3| {
            let floors = self.solids.floors().iter().filter(|floor| {
                let is_above = floor.center.y > ladder.tip.y + 1.0 && floor.center.y < ladder.anchor.y + 0.5;
                is_above && flat(floor.center - line).length() < floor.radius + 1.0
            });
            let high = floors.map(|floor| floor.center.y).max_by(f32::total_cmp);
            let ground = self.solids.ground(line.x, line.z);
            (
                ground.max(ladder.tip.y - hands),
                high.unwrap_or(ladder.anchor.y - hands),
            )
        };
        // Away from the trunk along which it leads. Without one, on the side where the hero is.
        let middle = ladder.tip.midpoint(ladder.anchor);
        let trunks = self.solids.capsules().iter().map(|trunk| {
            let (a, along) = (trunk.segment.a, trunk.segment.b - trunk.segment.a);
            let share = (middle - a).dot(along) / along.length_squared();
            let away = middle - (a + along * share.clamp(0.0, 1.0));
            (away.length() - trunk.radius, flat(away))
        });
        let trunk = trunks.min_by(|one, other| one.0.total_cmp(&other.0));
        let out = trunk
            .filter(|(gap, _)| *gap < 2.0)
            .map_or(own, |(_, out)| out.normalize_or(own));
        // Of all sides of the vine one on which there is room all the way up
        let line_on = |side: Vec3| ladder.tip.with_y(0.0) + side * self.tuning.climb.aside;
        let mut best = (f32::MIN, line_on(out));
        for side in [out, own].into_iter().chain(SIDES) {
            let line = line_on(side);
            let (low, high) = span(line);
            let from = line.with_y(low + MIDDLE);
            let is_open = self
                .solids
                .cast(self.nearby, from, Vec3::Y * (high - low), WIDTH)
                .is_none();
            let score = side.dot(out) + 0.3 * side.dot(own) + if is_open { 3.0 } else { 0.0 };
            if score > best.0 {
                best = (score, line);
            }
        }
        let line = best.1;
        let (low, high) = span(line);
        self.motion.mode = Mode::Climb {
            vine,
            line,
            low,
            high,
            up: if soles.y > high - 1.5 { -1.0 } else { 1.0 },
        };
        self.begin_anew();
        self.motion.pace = Vec3::ZERO;
        self.out.sound(Sound::VineGrab, self.hands());
    }

    fn climb(&mut self, vine: usize, line: Vec3, low: f32, high: f32, mut up: f32) -> f32 {
        let into = flat(self.vines.0[vine].tip - line).normalize_or(self.body.forward());
        let mut soles = self.soles();
        if let Some(go) = self.keys()
            && go.dot(into).abs() > 0.3
        {
            // Towards the trunk is up. Who steers like this no longer goes where he clicked.
            up = go.dot(into).signum();
            self.give_up();
        }
        let beside = flat(line - soles);
        soles += beside.clamp_length_max(5.0 * STEP_SECONDS);
        let speed = if beside.length() < 0.6 {
            self.tuning.climb.speed * self.vigour * up
        } else {
            0.0
        };
        // Onto a vine that ends high the hero pulls himself up.
        let least = low.min(soles.y + 6.0 * STEP_SECONDS);
        soles.y = (soles.y + speed * STEP_SECONDS).max(least);
        let floor = self.platform_at(line.with_y(high)).is_some();
        let has_arrived = if up > 0.0 {
            soles.y >= high
        } else {
            soles.y <= low + 0.01 && self.solids.ground(line.x, line.z) >= low - 0.3
        };
        let mover = &mut self.body.mover;
        if up > 0.0 && soles.y >= high {
            soles.y = high;
        }
        (mover.feet, mover.velocity, mover.ground) = (soles, Vec3::Y * speed, None);
        self.motion.mode = Mode::Climb {
            vine,
            line,
            low,
            high,
            up,
        };
        self.motion.highest = soles.y;
        self.turn_to(into);
        if !has_arrived {
            return speed;
        }
        self.arrive_at(vine);
        let is_top = up > 0.0;
        if is_top && !floor {
            // Beside the platform: over its rim. Without any platform the hero waits at the end of the vine.
            let end = line.with_y(high);
            let away = self.solids.floors().iter().find(|floor| self.is_beside(floor, end));
            let Some(floor) = away else { return 0.0 };
            let place = floor.center - flat(floor.center - soles).normalize_or_zero() * (floor.radius - 0.6);
            let steps = 24;
            self.take_off(ts_traversal::velocity_to(soles, place, self.tuning.gravity, steps));
            self.motion.mode = Mode::Flight {
                left: steps,
                vine: None,
                grip: 0.0,
            };
            return 0.0;
        }
        // Firm ground under the feet.
        self.body.mover.feet.y += 0.02;
        self.body.mover.velocity = Vec3::ZERO;
        self.motion.mode = Mode::Foot;
        self.motion.left_vine = Some((vine, 0.0));
        0.0
    }

    fn rush_on(&mut self, way: Vec3, left: f32, seconds: f32, is_dodge: bool) {
        // A roll begins fast and ends slowly. On average both are as fast as asked for.
        let mut velocity = if is_dodge {
            way * (0.6 + 0.8 * left / seconds)
        } else {
            way
        };
        let before = self.body.mover.velocity;
        if is_dodge {
            let next = self.soles() + velocity * STEP_SECONDS * 2.0;
            // Nobody rolls off a platform.
            if self.is_on_ground()
                && self
                    .ways
                    .level(self.solids, next, velocity.length() * STEP_SECONDS * 2.0)
                    .is_none()
            {
                velocity = Vec3::ZERO;
            }
            self.body.mover.walk(self.solids, self.nearby, velocity);
        } else if self.is_on_ground() {
            self.body.mover.walk(self.solids, self.nearby, velocity);
        } else {
            self.body.mover.fly(self.solids, self.nearby, velocity);
        }
        self.motion.highest = self.motion.highest.max(self.soles().y);
        self.body.turn_to(way, 0.5);
        if self.is_on_ground() {
            self.motion.firm = self.soles();
        }
        let left = left - STEP_SECONDS;
        if left > 0.5 * STEP_SECONDS {
            self.motion.mode = Mode::Rush {
                way,
                left,
                seconds,
                is_dodge,
            };
            return;
        }
        // On with the speed of a runner.
        self.motion.mode = Mode::Foot;
        self.motion.pace = velocity.clamp_length_max(self.tuning.run.speed);
        if !self.is_on_ground() {
            let onward = way.clamp_length_max(self.tuning.run.speed);
            self.body.mover.velocity = onward + Vec3::Y * before.y.min(0.0);
        }
    }

    /// Nobody leaves the world, whatever happens.
    fn stay_in_the_world(&mut self) {
        let half = 0.5 * self.solids.terrain().scale().x - 1.5;
        let feet = &mut self.body.mover.feet;
        (feet.x, feet.z) = (feet.x.clamp(-half, half), feet.z.clamp(-half, half));
        let ground = self.solids.ground(feet.x, feet.z);
        if feet.y < ground - 1.0 {
            feet.y = ground + 0.05;
            self.body.mover.velocity = Vec3::ZERO;
        }
    }
}
