//! Every movement of the hero, 60 times a second.

mod journey;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use ts_arsenal::{Form, Weapon};
use ts_collision::{Floor, Mover, Nearby, STEP_SECONDS, Solids};
use ts_contracts::{
    Act, Banner, Body, Burst, Conditions, Dash, Deed, Effect, Enemy, Game, Harm, Hero, Intent, LONGEST_FRAME, Life,
    MainAction, MainCamera, PlaySound, Realm, Shake, Sound, Strike, Target, Vines, Way, Wound,
};
use ts_nav::{Arrival, Walk, Ways};
use ts_traversal::{
    Flight, Help, Mark, Moment, Settling, Soles, Tuning, bend, distance_to_grip, flat, is_free, leap, ledge, push_off,
    push_towards, release, tuning,
};

use crate::people::{self, People};
use crate::pointer::{self, Met, Shown, Spot};
use crate::vines::Ropes;
use journey::{Asked, Far, Trip};

pub use journey::{forget, look_around};

/// The ways through this forest: those on foot, and the map for far ones, which lead over the vines as well.
#[derive(Resource)]
pub struct Paths {
    pub ways: Ways,
    far: Far,
}

pub fn know_the_ways(mut commands: Commands, realm: Res<Realm>, vines: Res<Vines>) {
    let ways = Ways::new(&realm.solids, crate::hero::shape());
    let far = Far::new(&ways, &realm, &vines);
    commands.insert_resource(Paths { ways, far });
}

/// How the hero moves in this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// On foot, or falling.
    Foot,
    /// On an arc that was planned and takes `left` more steps. The hands take hold of `vine` within `grip` metres of it.
    Flight { left: u32, vine: Option<usize>, grip: f32 },
    /// Hangs on a vine. The hands that caught it beside its lower end, or while the hero fell, still are away from there.
    Swing { vine: usize, slack: Settling },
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
    /// Up to an enemy, wherever he goes meanwhile, until the weapon reaches him.
    Foe(Entity),
}

/// The goal of the last click, for clicks that repeat it.
#[derive(Clone, Copy, Debug)]
struct Click {
    /// Where in the picture it was, as a direction that the camera sees.
    at: Vec3,
    /// Seconds since the last one at that place, and whether the picture was moving on under the pointer then.
    since: f32,
    is_on_the_way: bool,
}

/// A dodge that was asked for and could not begin yet: where to, and for how many seconds it still counts.
#[derive(Clone, Copy, Debug)]
struct Wish {
    way: Vec3,
    left: f32,
}

/// What the button went down on, as long as it is held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Press {
    #[default]
    Nothing,
    /// An enemy.
    Foe,
    /// Somebody of the village.
    Person,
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
    /// The far way that he goes by himself. The goal is what comes next on it.
    trip: Option<Trip>,
    /// The goal that is left of a journey which has ended on a vine. It counts until he has ground under his feet.
    leftover: Option<Goal>,
    walk: Walk,
    /// Where the current way was looked for and where it leads to, how it ends, and whether it was looked for a second time.
    began: Vec3,
    aimed: Vec3,
    arrival: Arrival,
    is_retry: bool,
    /// Velocity over the ground that the hero gives itself, and the one that blows give it.
    pace: Vec3,
    shove: Vec3,
    press: Press,
    held: f32,
    clicked: Option<Click>,
    /// The enemy that was clicked last, and the ground under him now if the hero runs to him.
    pub foe: Option<Entity>,
    foe_at: Vec3,
    /// The person who was clicked last, until the player wants something else or the hero stands there and turns to an enemy. He stops
    /// before her and looks at her.
    pub person: Option<Entity>,
    /// A click has asked for a conversation, and Enter has to follow. [`crate::action::choose`] cannot see to that itself: the fights read
    /// the intent at the same time, and in no fixed order.
    pub asks: bool,
    /// Seconds for which he stands still, because a conversation begins.
    halt: f32,
    /// A conversation has turned him, and no step has come since. `ts_contracts` remembers how he looked before a step only while the game
    /// runs, and that is still from before the conversation.
    pub has_listened: bool,
    /// The last step has turned him to the enemy that he strikes at.
    has_faced: bool,
    dodge: Option<Wish>,
    /// Seconds in which the keys have not got him on, and where they led when he began to go around what stands there.
    caught: f32,
    around: Option<Vec3>,
    /// The keys that are down led him through the air. Until they have been let go once they lead to the rim of a platform, not over it.
    has_flown: bool,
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
    /// The ladder that he has just climbed to its end, and where that is.
    done: Option<(usize, Vec3)>,
    /// The upper end of the vine in his hands, by which he knows that it is still the same one, and which list of vines it is from.
    anchor: Vec3,
    renewed: u32,
    moment: Moment,
    /// Seconds played that the game does not know yet, and those since it was told where the hero is.
    pub seconds: f32,
    pub unnoted: f32,
    /// Where the soles are shown, in the step before and in this one.
    soles: [Soles; 2],
}

impl Motion {
    pub fn at(feet: Vec3) -> Self {
        Self {
            mode: Mode::Foot,
            goal: None,
            by: None,
            trip: None,
            leftover: None,
            walk: Walk::default(),
            began: feet,
            aimed: feet,
            arrival: Arrival::There,
            is_retry: false,
            pace: Vec3::ZERO,
            shove: Vec3::ZERO,
            press: Press::Nothing,
            held: 0.0,
            clicked: None,
            foe: None,
            foe_at: feet,
            person: None,
            asks: false,
            halt: 0.0,
            has_listened: false,
            has_faced: false,
            dodge: None,
            caught: 0.0,
            around: None,
            has_flown: false,
            highest: feet.y,
            firm: feet,
            searched: 0.0,
            rest: 0.0,
            stride: 0.0,
            leap: None,
            left_vine: None,
            done: None,
            anchor: Vec3::ZERO,
            renewed: 0,
            moment: Moment::default(),
            seconds: 0.0,
            unnoted: 0.0,
            soles: [Soles::default(); 2],
        }
    }

    pub fn holds_vine(&self) -> bool {
        matches!(self.mode, Mode::Swing { .. } | Mode::Climb { .. })
    }

    /// Whether the hero runs to the enemy that was clicked.
    pub fn pursues(&self) -> bool {
        matches!(self.goal, Some(Goal::Foe(_)))
    }

    /// Whether the hero has let go of this vine during the last seconds.
    pub fn has_just_left(&self, vine: usize, seconds: f32) -> bool {
        self.left_vine
            .is_some_and(|(left, since)| left == vine && since < seconds)
    }

    /// Whether this ladder leads back to where the hero has just come from. It counts again as soon as he has moved on.
    pub fn has_just_climbed(&self, vine: usize) -> bool {
        self.done.is_some_and(|(done, _)| done == vine)
    }

    /// The velocity with which he runs, or nothing if he stands.
    fn course(&self) -> Option<Vec3> {
        /// Slower than this he stands, in metres per second.
        const STANDS: f32 = 0.3;
        Some(self.pace).filter(|pace| pace.length_squared() > STANDS * STANDS)
    }

    /// Straight ahead: where he runs, or else where he looks. Whoever strikes on the way looks somewhere else.
    pub fn ahead(&self, body: &Body) -> Vec3 {
        self.course().map_or(body.forward(), Vec3::normalize)
    }

    /// How much higher than its body the hero is shown, `share` of the way from the last step to this one.
    pub fn shown_above(&self, share: f32) -> f32 {
        let [before, now] = self.soles.map(|soles| soles.above());
        before + (now - before) * share
    }

    /// The forest has other vines now. Nothing that was planned with the old ones counts any longer.
    fn forget_vines(&mut self) {
        if matches!(self.goal, Some(Goal::Vine(_))) {
            self.goal = None;
        }
        (self.by, self.left_vine, self.done, self.leap) = (None, None, None, None);
        self.trip = None;
        self.walk.clear();
        if let Mode::Flight { vine, .. } = &mut self.mode {
            *vine = None;
        }
    }

    /// Where a click sends the hero, for the mark on the ground.
    pub fn destination(&self) -> Option<Vec3> {
        if let Some(trip) = &self.trip {
            return Some(trip.to());
        }
        match self.goal? {
            // On foot he ends beside whatever stands there.
            Goal::Place(place) if self.by.is_none() => self.walk.end().or(Some(place)),
            Goal::Place(place) | Goal::Down(place) => Some(place),
            Goal::Vine(_) | Goal::Foe(_) => None,
        }
    }

    /// The vine that the hero gets next into his hands: the one to which he flies or runs.
    fn next_vine(&self) -> Option<usize> {
        match self.mode {
            Mode::Flight { vine: Some(vine), .. } => Some(vine),
            _ => self.by,
        }
    }

    /// Whether he still makes for what is left of a journey, because the player has not sent him anywhere since it has ended.
    fn follows_leftover(&self) -> bool {
        self.leftover.is_some() && self.goal == self.leftover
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
impl Motion {
    /// Whether a way was looked for in this step, and how many corners fit into the memory of the way.
    pub fn effort(&self) -> (bool, usize) {
        (self.searched == 0.0, self.walk.route.capacity())
    }
}

#[cfg(test)]
impl Paths {
    /// Whether the far map has looked at the whole forest.
    pub fn is_known(&self) -> bool {
        self.far.is_known()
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
    banners: MessageWriter<'w, Banner>,
}

impl Out<'_> {
    fn sound(&mut self, sound: Sound, at: Vec3) {
        self.sounds.write(PlaySound { sound, at: Some(at) });
    }

    fn burst(&mut self, effect: Effect, at: Vec3, toward: Vec3) {
        self.bursts.write(Burst { effect, at, toward });
    }
}

/// The life of an enemy may be over, though its body still stands there.
type Enemies<'w, 's> = Query<'w, 's, (Entity, &'static Body, Option<&'static Life>), (With<Enemy>, Without<Hero>)>;

/// Everybody who can still be fought.
fn alive<'a>(enemies: &'a Enemies) -> impl Iterator<Item = (Entity, &'a Body)> {
    let alive = enemies
        .iter()
        .filter(|(.., life)| life.is_none_or(|life| life.now > 0.0));
    alive.map(|(enemy, body, _)| (enemy, body))
}

/// Everybody else.
#[derive(SystemParam)]
pub struct Others<'w, 's> {
    enemies: Enemies<'w, 's>,
    people: People<'w, 's>,
    /// The bodies of those who are close to the hero. People come last: whoever pushes him, he does not get into them.
    near: Local<'s, Vec<Mover>>,
}

/// How far every blow with this weapon reaches. Nothing for one that shoots.
fn reach(weapon: &Weapon) -> Option<f32> {
    weapon.blows.iter().try_fold(f32::MAX, |least, blow| match blow.form {
        Form::Swing { reach, .. } | Form::Chain { reach, .. } => Some(least.min(reach)),
        Form::Shot { .. } => None,
    })
}

pub fn advance(
    mut intent: ResMut<Intent>,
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
    mut heroes: Query<(
        Entity,
        &Hero,
        &mut Body,
        &mut Motion,
        &mut Way,
        &mut Act,
        &mut Conditions,
    )>,
    mut others: Others,
    cameras: Query<&Transform, With<MainCamera>>,
    mut asked: Asked,
) {
    let (Some(game), Ok((hero, armed, mut body, mut motion, mut way, mut act, mut conditions))) =
        (game, heroes.single_mut())
    else {
        ropes.sway(&mut vines, None);
        return;
    };
    motion.has_listened = false;
    if std::mem::take(&mut motion.asks) {
        intent.main = true;
    }
    let Paths { ways, far } = &mut *paths;
    if motion.renewed != ropes.renewed {
        motion.renewed = ropes.renewed;
        motion.forget_vines();
        if !far.is_of(&vines) {
            *far = Far::new(ways, &realm, &vines);
        }
        let is_there = |vine: usize| vines.0.get(vine).is_some_and(|vine| vine.anchor == motion.anchor);
        if motion.vine().is_some_and(|vine| !is_there(vine)) {
            // The vine in his hands is gone. He flies on with the speed that he had.
            let velocity = body.mover.velocity;
            body.mover.launch(velocity);
            motion.mode = Mode::Foot;
        }
    }
    // First the vines, so that a planned leap meets them where it expects them.
    ropes.sway(&mut vines, motion.vine());
    let Others { enemies, people, near } = &mut others;
    near.clear();
    let is_near = |feet: Vec3| feet.distance_squared(body.mover.feet) < NEAR * NEAR;
    let bodies = enemies.iter().map(|(_, enemy, _)| &enemy.mover);
    near.extend(bodies.filter(|enemy| is_near(enemy.feet)).cloned());
    let foes = near.len();
    let places = people::places(people).map(|(_, feet)| feet);
    near.extend(places.filter(|feet| is_near(*feet)).map(people::body));
    let person = motion.person.and_then(|person| people.get(person).ok());
    let tuning = tuning();
    let is_busy = matches!(act.deed, Some(Deed::Windup | Deed::Attack(_) | Deed::Cast(_)));
    let mut step = Step {
        tuning,
        help: tuning.help(game.0.difficulty),
        radius: ts_rules::trial(game.0.difficulty).catch_radius,
        vigour: conditions.pace() * if is_busy { tuning.run.busy } else { 1.0 },
        facing: (target.0.filter(|_| is_busy))
            .and_then(|target| enemies.get(target).ok())
            .map(|(_, enemy, _)| enemy.mover.feet - body.mover.feet),
        reach: reach(ts_arsenal::weapon(armed.weapon())),
        intent: &intent,
        eye: cameras.single().ok().map(|camera| camera.rotation),
        solids: &realm.solids,
        others: near,
        people: &near[foes..],
        person: person.map(|(.., place)| place.translation),
        vines: &mut vines,
        ropes: &mut ropes,
        ways,
        far,
        beaten: game.0.bosses_defeated.into(),
        is_hunted: false,
        nearby: &mut nearby,
        body: &mut body,
        motion: &mut motion,
        out: &mut out,
        hero,
    };
    let (soles, was_on_ground) = (step.soles(), step.is_on_ground());
    step.pass_time();
    for dash in dashes.read() {
        let seconds = dash.seconds.max(STEP_SECONDS);
        step.rush(flat(dash.way) / seconds, seconds, false);
    }
    // Whether somebody has hurt him, or only a fall.
    let mut wound: Option<bool> = None;
    for Wound { strike, .. } in wounds.read().filter(|wound| wound.strike.to == hero) {
        step.take_push(strike.push);
        wound = Some(strike.by.is_some() || wound == Some(true));
    }
    step.heed(&mut asked, wound, people);
    step.listen(enemies, people);
    step.pursue(enemies);
    if intent.dodge {
        step.wish_to_dodge();
    }
    if intent.main && matches!(*action, MainAction::Talk(_)) {
        step.stand_still();
    }
    if conditions.stunned <= 0.0 {
        match *action {
            MainAction::LetGo if intent.main => step.let_go(),
            MainAction::Grab(vine) if intent.main => step.grab(vine),
            // Whoever holds Enter in the air keeps his hands open: the next vine that comes within reach is caught.
            MainAction::Grab(vine) if intent.is_main_held && step.is_in_the_air() => step.grab(vine),
            _ => {}
        }
        if step.dodge() {
            act.begin(Deed::Dodge, tuning.dodge.seconds);
            conditions.untouchable = conditions.untouchable.max(tuning.dodge.untouchable);
        }
    }
    step.travel();
    let velocity = step.body.mover.velocity;
    let climbing = step.go();
    // Whoever runs into water only gets his feet wet. There his steps splash.
    if !(was_on_ground && step.is_on_foot()) {
        step.fall_in(soles, velocity);
    }
    step.show_soles(soles, was_on_ground);
    step.report(&mut asked.journey);
    let next = motion.way(climbing);
    way.set_if_neq(next);
}

/// Before every step, also while the game stands still: a glide over a root is over then.
pub fn rest(mut heroes: Query<&mut Motion>) {
    for mut motion in &mut heroes {
        motion.soles[0] = motion.soles[1];
    }
}

/// Shows the hero where his soles glide to, and not where the last step has put the body. `ts_contracts` has written the place of
/// the body itself just before.
pub fn show_soles(fixed: Res<Time<Fixed>>, mut heroes: Query<(&Motion, &Body, &mut Transform), With<Hero>>) {
    for (motion, body, mut shown) in &mut heroes {
        // Shown between how he looked before the conversation and now he would tremble instead of turning, and flick back when it ends.
        let share = if motion.has_listened {
            1.0
        } else {
            fixed.overstep_fraction()
        };
        shown.translation.y += motion.shown_above(share);
        if motion.has_listened {
            shown.rotation = Quat::from_rotation_y(body.yaw);
        }
    }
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
    /// How far the weapon in his hands reaches, if it is one for close combat.
    reach: Option<f32>,
    intent: &'a Intent,
    /// How the camera is turned, by which the pointer was read.
    eye: Option<Quat>,
    solids: &'a Solids,
    /// Enemies and people near by, and the people alone
    others: &'a [Mover],
    people: &'a [Mover],
    /// Where the person stands to whom he was sent.
    person: Option<Vec3>,
    vines: &'a mut Vines,
    ropes: &'a mut Ropes,
    ways: &'a mut Ways,
    far: &'a mut Far,
    /// The lords of the forest that have fallen, by their bits, and whether an enemy is near who knows of him.
    beaten: u32,
    is_hunted: bool,
    nearby: &'a mut Nearby,
    body: &'a mut Body,
    motion: &'a mut Motion,
    out: &'a mut Out<'w>,
    hero: Entity,
}

/// Whoever is farther away than this does not touch him in one step.
const NEAR: f32 = 6.0;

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

    /// The surface of the water or the mud above his soles. Nothing where it is dry, as on a stone or a platform.
    fn surface(&self) -> Option<Vec3> {
        let soles = self.soles();
        let surface = soles.with_y(self.solids.water(soles.x, soles.z)?);
        (surface.y - soles.y > self.tuning.wade.wet).then_some(surface)
    }

    /// Whether he can run now.
    fn is_on_foot(&self) -> bool {
        self.motion.mode == Mode::Foot && self.is_on_ground()
    }

    /// Whether his hands are free up there.
    fn is_in_the_air(&self) -> bool {
        matches!(self.motion.mode, Mode::Foot | Mode::Flight { .. }) && !self.is_on_ground()
    }

    /// Direction from the keys W, A, S and D.
    fn keys(&self) -> Option<Vec3> {
        let go = flat(self.intent.go);
        (go.length_squared() > 0.01).then(|| go.clamp_length_max(1.0))
    }

    fn pass_time(&mut self) {
        // Also in a roll, and while he gets up from a fall.
        if self.is_on_ground() && self.keys().is_none() {
            self.motion.has_flown = false;
        }
        let (soles, far) = (self.soles(), self.tuning.climb.done);
        let motion = &mut *self.motion;
        motion.done = motion.done.filter(|(_, end)| end.distance(soles) < far);
        motion.seconds += STEP_SECONDS;
        motion.unnoted += STEP_SECONDS;
        motion.rest -= STEP_SECONDS;
        motion.halt -= STEP_SECONDS;
        motion.searched += STEP_SECONDS;
        if let Some((_, since)) = &mut motion.left_vine {
            *since += STEP_SECONDS;
        }
        if let Some(click) = &mut motion.clicked {
            click.since += STEP_SECONDS;
        }
        motion.dodge = motion.dodge.and_then(|wish| {
            let left = wish.left - STEP_SECONDS;
            (left > 0.0).then_some(Wish { left, ..wish })
        });
        motion.shove -= motion.shove.clamp_length_max(20.0 * STEP_SECONDS);
    }

    // ---- What the player asks for ----

    fn listen(&mut self, enemies: &Enemies, people: &People) {
        let intent = self.intent;
        if !intent.click && !intent.is_held {
            // Whoever ran after the pointer stops where the button is let go.
            let has_followed = self.motion.press == Press::Following && self.motion.held > self.tuning.press.slow;
            if let Some(Goal::Place(place)) = self.motion.goal
                && self.motion.press == Press::Following
            {
                if has_followed {
                    self.give_up();
                } else if self.is_on_foot() && self.is_far(place) {
                    // It was only a slow click.
                    self.set_out(place, true);
                }
            }
            (self.motion.held, self.motion.press) = (0.0, Press::Nothing);
            return;
        }
        let Some(ray) = intent.pointer else { return };
        // The picture moves on while the hero leaps, swings and climbs. As long as the pointer rests in it, the player still means
        // what he clicked, however often he repeats it.
        let is_on_the_way = self.goes_over_vines();
        let is_the_same = self.rests_since_click(ray, is_on_the_way);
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
            let (motion, right_on) = (&*self.motion, self.tuning.pointer.right_on);
            let (again, clear) = (self.tuning.catch.again, self.tuning.catch.clear);
            // A vine in front of the next platform, or a ladder at its rim: whoever does not click right on it wants to get to the
            // platform. Vines also sway through the view.
            let next = self.next_platform(shown.place);
            let is_in_front = |index: usize| {
                next.is_some_and(|floor| {
                    let vine = vines.0[index];
                    !vine.is_ladder || flat(vine.anchor - floor.center).length() < floor.radius + 1.0
                })
            };
            let is_up_here = self.platform_at(soles).is_some();
            let ease = |index: usize| {
                let (vine, way) = (vines.0[index], ropes.all[index].tip - hands);
                // From one platform nobody gets to the ladder of another one, except over that one.
                let is_over_there = vine.is_ladder && is_up_here && is_in_front(index);
                let is_out_of_reach = held == Some(index) || flat(way).length() > 40.0 || is_over_there;
                // It swings past the hero while he clicks on something else. On a ladder that is only one tap too many.
                let is_left = motion.has_just_left(index, if vine.is_ladder { again } else { clear });
                if is_out_of_reach || is_left || passed == Some(index) {
                    0.0
                } else if !vine.is_ladder {
                    // On foot only a leap leads there.
                    let is_near = held.is_some() || (-8.0..rise).contains(&way.y);
                    let strict = if is_in_front(index) { right_on } else { 1.0 };
                    f32::from(u8::from(is_near)) * strict
                } else if soles.y > vine.tip.y + 2.0 || is_in_front(index) {
                    // The upper end of a ladder stands where the hero walks. Only a click right on it leads down.
                    right_on * if is_in_front(index) { right_on } else { 1.0 }
                } else {
                    1.0
                }
            };
            let middle = self.body.mover.center();
            let places = people::places(people);
            let spot = pointer::look(
                ray,
                self.solids,
                self.nearby,
                middle,
                alive(enemies),
                places,
                vines,
                ease,
            );
            // Whatever is clicked, the player leads him from here on.
            if !is_the_same {
                self.end_journey();
            }
            let person = match spot {
                Spot::Enemy(enemy) => {
                    self.motion.foe = Some(enemy);
                    self.visit(None);
                    // Whoever is on a vine or taps on for the way over one is only shown his target.
                    if !is_the_same && self.goes_on_foot() {
                        self.motion.press = Press::Foe;
                        if self.reach.is_some() {
                            self.go_after(enemy);
                            self.remember_click(ray);
                        }
                    }
                    return;
                }
                _ if is_the_same => {
                    if !matches!(self.motion.goal, Some(Goal::Vine(_))) {
                        self.motion.press = Press::Ground;
                    }
                    if let Some(click) = &mut self.motion.clicked {
                        (click.since, click.is_on_the_way) = (0.0, is_on_the_way);
                    }
                    return;
                }
                Spot::Person(person) => {
                    let place = people.get(person).map_or(shown.place, |(.., place)| place.translation);
                    self.motion.press = Press::Person;
                    self.set_goal(Goal::Place(place));
                    Some((person, place))
                }
                Spot::Vine(vine) => {
                    self.motion.done = self.motion.done.filter(|(done, _)| *done != vine);
                    self.set_goal(Goal::Vine(vine));
                    None
                }
                Spot::Place(_) => {
                    self.motion.press = Press::Ground;
                    self.go_to(ray, shown);
                    None
                }
            };
            self.motion.foe = None;
            self.visit(person);
            self.remember_click(ray);
        } else if self.motion.press != Press::Nothing {
            self.motion.held += STEP_SECONDS;
            // Whoever fights hand to hand and follows the pointer does not run past an enemy that it finds.
            if self.motion.press == Press::Following
                && self.reach.is_some()
                && self.goes_on_foot()
                && let Some(foe) = pointer::enemy(ray, self.solids, self.nearby, alive(enemies))
            {
                (self.motion.press, self.motion.foe) = (Press::Foe, Some(foe));
                self.go_after(foe);
            }
            if self.motion.press == Press::Foe && self.stays_on_foe(ray, enemies) {
                return;
            }
            // As long as the pointer rests or shows her, only the person is meant.
            let is_shown = |(person, _)| Some(person) == self.motion.person;
            if self.motion.press == Press::Person
                && (self.rests(ray) || people::shown(ray, people::places(people)).is_some_and(is_shown))
            {
                return;
            }
            // On the way over a vine a slow click stays one, because the picture has moved on before it ends. So does one on an enemy or a
            // person: whoever aims at him with a bow does not want to go there.
            let press = &self.tuning.press;
            let is_on_ground = !matches!(self.motion.press, Press::Foe | Press::Person);
            let is_running = self.is_on_foot() && self.motion.by.is_none() && is_on_ground;
            if !is_the_same && self.motion.held > if is_running { press.hold } else { press.slow } {
                self.follow_pointer(ray);
            }
        }
    }

    /// Somebody who was clicked and where she stands, or nobody any longer.
    fn visit(&mut self, person: Option<(Entity, Vec3)>) {
        self.motion.person = person.map(|(person, _)| person);
        self.person = person.map(|(_, place)| place);
    }

    /// Whether the pointer still is where it was in the picture at the last click.
    fn rests(&self, ray: Ray3d) -> bool {
        let click = self.motion.clicked.zip(self.in_picture(ray));
        click.is_some_and(|(click, now)| click.at.distance(now) < self.tuning.press.still)
    }

    fn remember_click(&mut self, ray: Ray3d) {
        self.motion.clicked = self.in_picture(ray).map(|at| Click {
            at,
            since: 0.0,
            is_on_the_way: self.goes_over_vines(),
        });
    }

    /// Whether he runs now or as soon as he has ground under his feet, with no vine in between.
    fn goes_on_foot(&self) -> bool {
        matches!(
            self.motion.mode,
            Mode::Foot | Mode::Rush { .. } | Mode::Flight { vine: None, .. }
        )
    }

    /// Sends the hero to an enemy. [`Self::pursue`] knows where he is.
    fn go_after(&mut self, foe: Entity) {
        if self.motion.goal == Some(Goal::Foe(foe)) {
            return;
        }
        self.motion.goal = Some(Goal::Foe(foe));
        // To somebody who moves the way is looked for again in any case.
        self.motion.is_retry = true;
        self.begin_anew();
    }

    /// Where an enemy is who can still be fought, and the free space between him and the hero over the ground.
    fn find_foe(&self, foe: Entity, enemies: &Enemies) -> Option<(Vec3, f32)> {
        let (_, body, life) = enemies.get(foe).ok()?;
        let mover = &body.mover;
        let gap = flat(mover.feet - self.soles()).length() - mover.shape.radius;
        life.is_none_or(|life| life.now > 0.0).then_some((mover.feet, gap))
    }

    /// The button is held on an enemy. Whoever fights him hand to hand stays on his heels as long as the pointer rests or shows him.
    /// Returns whether that is all that the press means.
    fn stays_on_foe(&mut self, ray: Ray3d, enemies: &Enemies) -> bool {
        let foe = self.motion.foe.filter(|_| self.goes_on_foot());
        let found = foe.and_then(|foe| Some((foe, self.find_foe(foe, enemies)?.1)));
        let Some((foe, gap)) = found else {
            // He has fallen, or the hero is on a vine by now. The press has done what it was for.
            self.motion.press = Press::Nothing;
            return true;
        };
        let Some(reach) = self.reach else { return false };
        // The picture moves on under the pointer while he runs, and so does the enemy.
        if !self.rests(ray) && pointer::enemy(ray, self.solids, self.nearby, alive(enemies)) != Some(foe) {
            return false;
        }
        // For one to whom no way led he sets out again now and then, and for nobody in every step. Keys go before the pointer.
        let has_arrived = self.motion.arrival == Arrival::There;
        let patience = if has_arrived {
            self.tuning.press.search
        } else {
            self.tuning.chase.patience
        };
        let has_waited = self.motion.searched > patience && self.keys().is_none();
        if self.motion.goal.is_none() && gap > reach && has_waited {
            self.go_after(foe);
        }
        true
    }

    /// An enemy does not wait: the way to him leads to where he is now. It ends where the weapon reaches him, or if there is nobody to
    /// fight any longer.
    fn pursue(&mut self, enemies: &Enemies) {
        let Some(Goal::Foe(foe)) = self.motion.goal else { return };
        let found = self.find_foe(foe, enemies).filter(|_| self.goes_on_foot());
        let (press, chase) = (&self.tuning.press, &self.tuning.chase);
        let near = self.reach.map_or(f32::MAX, |reach| chase.near * reach);
        let Some((place, gap)) = found.filter(|(_, gap)| *gap > near) else {
            return self.give_up();
        };
        // Under one that flies
        let place = pointer::below(self.solids, place);
        self.motion.foe_at = place;
        // From far away it does not matter where exactly he stands, and there a search takes longest.
        let has_moved = flat(place - self.motion.aimed).length() > press.same.max(chase.late * gap);
        // Running begins the first way, and from the end of one that does not lead to him it goes on from there or not at all. So
        // nobody looks again and again for a way that there is not.
        if has_moved
            && self.is_on_foot()
            && self.motion.walk.end().is_some()
            && self.motion.searched >= press.search
            && (self.motion.arrival == Arrival::There || self.ways.is_clear(self.solids, self.soles(), place))
        {
            self.look_for_way();
            self.motion.walk.follow();
        }
    }

    /// Another platform than the one where the hero stands, if the pointer shows it and a vine leads there.
    fn next_platform(&self, place: Vec3) -> Option<Floor> {
        let soles = self.soles();
        let floor = self.platform_at(place).filter(|_| self.is_on_foot())?;
        if self.platform_at(soles) == Some(floor) {
            return None;
        }
        self.vine_to(soles, place).map(|_| floor)
    }

    /// Direction of a ray as the camera sees it. It is the same as long as the pointer rests in the picture.
    fn in_picture(&self, ray: Ray3d) -> Option<Vec3> {
        Some(self.eye?.inverse() * *ray.direction)
    }

    /// Whether the pointer still rests where it was in the picture at the click that set the goal, while the picture moves on. A
    /// hero who has just got off a vine may be there already: whoever taps on for a moment does not mean something new.
    fn rests_since_click(&self, ray: Ray3d, is_on_the_way: bool) -> bool {
        let press = &self.tuning.press;
        self.motion
            .clicked
            .zip(self.in_picture(ray))
            .is_some_and(|(before, now)| {
                let counts = is_on_the_way || (before.is_on_the_way && before.since < press.again);
                counts && before.at.distance(now) < press.still
            })
    }

    /// Whether the hero is on his way to a vine or to a platform behind one, or climbs to where he goes.
    fn goes_over_vines(&self) -> bool {
        let is_climbing = matches!(self.motion.mode, Mode::Climb { .. });
        match self.motion.goal {
            None | Some(Goal::Foe(_)) => false,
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
        if let Mode::Swing { vine, .. } = self.motion.mode {
            return self.looks_farther(vine);
        }
        if !self.is_on_foot() {
            return;
        }
        self.plan();
        if let Goal::Place(place) = goal
            && self.motion.by.is_none()
            && self.motion.trip.is_none()
            && gets_down
            && self.is_at_the_rim(place)
        {
            // Whoever stands at the rim of a platform already and clicks on the ground below wants to get down. On the way to the
            // rim the same click once more only leads there.
            self.motion.goal = Some(Goal::Down(place));
        }
    }

    /// Looks for the way to the goal: on foot, or else to the vine that leads on. On a journey the next vine is known. A place that is too
    /// far for both begins one.
    fn plan(&mut self) {
        self.motion.by = self.motion.trip.as_ref().and_then(Trip::next_vine);
        self.find_way();
        let Some(Goal::Place(place)) = self.motion.goal else {
            return;
        };
        if self.motion.trip.is_some() {
            return;
        }
        if self.motion.arrival == Arrival::Near
            && let Some(vine) = self.vine_to(self.soles(), place)
        {
            self.motion.by = Some(vine);
            self.find_way();
        } else if self.is_far(place) {
            self.set_out(place, true);
        }
    }

    /// The way that was planned does not count any longer, because the hero gets on differently. The goal stays.
    fn begin_anew(&mut self) {
        self.motion.by = None;
        self.motion.moment = Moment::default();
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
            Goal::Vine(vine) => self.ropes.all[vine].tip.y > low.y + self.tuning.swing.hands + self.highest_leap(),
            Goal::Foe(_) => false,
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
        let press = &self.tuning.press;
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
        self.motion.trip = None;
        self.visit(None);
        if !is_on_foot {
            return self.go_to(ray, shown);
        }
        if self.motion.by.is_some() {
            self.give_up();
        }
        let soles = self.soles();
        // Whoever follows the pointer wants to get on. A trunk only hides where to, and the way leads around it. A slow click still
        // means its foot.
        let is_hidden = matches!(shown.met, Met::Trunk(_)) && self.motion.held > press.slow;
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
        } else if known.is_none_or(|known| known.distance(place) > press.same) {
            // A search takes its time, and nobody notices that the hero looks around the trunks only eight times a second.
            if self.motion.searched < press.search {
                return;
            }
            self.motion.goal = Some(Goal::Place(place));
            self.find_way();
        } else if !is_hidden && self.motion.walk.idle() > 0.4 && self.is_at_the_rim(place) && self.motion.foe.is_none()
        {
            // For an enemy down there nobody leaps off a platform.
            self.motion.goal = Some(Goal::Down(place));
        }
    }

    /// Wants to go nowhere any longer.
    fn give_up(&mut self) {
        (self.motion.goal, self.motion.by) = (None, None);
    }

    /// Enter means a conversation, and from the next frame on the world stands still. The hero does so at once, whatever keys are down:
    /// nobody is caught in the middle of a stride.
    fn stand_still(&mut self) {
        self.give_up();
        (self.motion.pace, self.motion.shove, self.motion.dodge) = (Vec3::ZERO, Vec3::ZERO, None);
        self.motion.halt = LONGEST_FRAME.as_secs_f32();
    }

    /// The hero hangs on a vine, or has got to the end of one that he climbed. Whoever wanted more than that goes on from here.
    fn arrive_at(&mut self, vine: usize) {
        if self.motion.goal == Some(Goal::Vine(vine)) {
            self.motion.goal = None;
        }
        self.begin_anew();
        if matches!(self.motion.mode, Mode::Swing { .. }) {
            self.looks_farther(vine);
        }
    }

    /// Where the way on foot has to lead: to the goal, or to a vine.
    fn aim(&self) -> Option<Vec3> {
        let vine = match (self.motion.goal?, self.motion.by) {
            (Goal::Vine(vine), _) | (_, Some(vine)) => vine,
            (Goal::Place(place) | Goal::Down(place), None) => return Some(place),
            (Goal::Foe(_), None) => return Some(self.motion.foe_at),
        };
        // Below its end, on the level where the hero is.
        Some(self.ropes.all[vine].tip.with_y(self.soles().y))
    }

    fn find_way(&mut self) {
        self.look_for_way();
        self.motion.walk.begin();
    }

    fn look_for_way(&mut self) {
        let Some(aim) = self.aim() else { return };
        let soles = self.soles();
        self.motion.arrival = self.ways.find(self.solids, soles, aim, &mut self.motion.walk.route);
        (self.motion.began, self.motion.aimed) = (soles, aim);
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
            // Already in the air. Whoever jumped down or ran to an enemy has changed his mind, any other click still counts.
            if matches!(self.motion.goal, Some(Goal::Down(_) | Goal::Foe(_))) {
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
        distance_to_grip(&self.ropes.all[vine], self.hands(), self.tuning.catch.grip)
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
        self.motion.has_flown = true;
        self.motion.pace = Vec3::ZERO;
        self.motion.stride = 0.0;
        self.motion.done = None;
    }

    /// Lets go of the vine with the speed of the swing. The game helps to get where the hero seems to want.
    fn let_go(&mut self) {
        let Some(vine) = self.motion.vine() else { return };
        if matches!(self.motion.mode, Mode::Climb { .. }) {
            self.leave(vine, Vec3::ZERO);
            self.motion.mode = Mode::Foot;
            return self.take_over();
        }
        let velocity = push_off(self.ropes.all[vine].velocity, &self.tuning.swing);
        // Where the player points or steers, or else where the swing goes.
        let wish = self.wish_on_vine(vine);
        let is_against = flat(velocity).dot(wish) < 0.0 && flat(velocity).length() > 2.0;
        let own = if flat(velocity).length() > 1.0 {
            flat(velocity)
        } else {
            self.body.forward()
        };
        let release = (!is_against && wish != Vec3::ZERO)
            .then(|| self.find_release(vine, velocity, wish))
            .flatten()
            .or_else(|| self.find_release(vine, velocity, own));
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

    fn find_release(&mut self, held: usize, velocity: Vec3, towards: Vec3) -> Option<ts_traversal::Release> {
        let (soles, gravity) = (self.soles(), self.tuning.gravity);
        let (solids, nearby, vines) = (self.solids, &mut *self.nearby, &*self.vines);
        let ropes = self.ropes.all.iter().enumerate();
        let others = ropes.filter(|(index, _)| *index != held && !vines.0[*index].is_ladder);
        release(
            soles,
            velocity,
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
        self.ropes.release(vine);
        self.vines.0[vine].tip = self.ropes.all[vine].tip;
        let hands = self.hands();
        self.out.sound(Sound::VineRelease, hands);
        self.out.burst(Effect::Leaves, hands, velocity * 0.2);
        if velocity.length() > 4.0 {
            self.out.sound(Sound::Whoosh, hands);
        }
    }

    /// The hands close around a vine, and the hero swings on with its momentum. What was speed along the vine is not gone at once:
    /// the vine takes the weight and gives way a little.
    fn hold(&mut self, vine: usize) {
        let hands = self.hands();
        let rope = &mut self.ropes.all[vine];
        let speed = rope.take_hold(self.body.mover.velocity);
        self.motion.mode = Mode::Swing {
            vine,
            slack: Settling {
                off: hands - rope.tip,
                speed,
            },
        };
        self.motion.anchor = rope.anchor;
        self.arrive_at(vine);
        self.motion.highest = self.soles().y;
        self.out.sound(Sound::VineGrab, hands);
        self.out.burst(Effect::Leaves, hands, Vec3::NEG_Y);
    }

    /// Somebody asks for a roll. The hero remembers it, because he may still be busy with something else.
    fn wish_to_dodge(&mut self) {
        // On a vine there is no ground to roll on.
        if self.motion.holds_vine() {
            return;
        }
        // Away from the enemy, and not back to him afterwards
        if self.motion.pursues() {
            self.give_up();
        }
        if self.motion.press == Press::Foe {
            self.motion.press = Press::Nothing;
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
        self.motion.dodge = Some(Wish {
            way: way.normalize_or(self.body.forward()),
            left: self.tuning.dodge.patience,
        });
    }

    /// Begins the roll that was asked for, if the hero can.
    fn dodge(&mut self) -> bool {
        let dodge = &self.tuning.dodge;
        if !self.is_on_foot() || self.motion.rest > 0.0 {
            return false;
        }
        let Some(wish) = self.motion.dodge.take() else {
            return false;
        };
        // Whoever has turned to another key meanwhile rolls there.
        let way = self.keys().map_or(wish.way, |keys| keys.normalize_or(wish.way));
        let way = way * dodge.length / dodge.seconds;
        self.rush(way, dodge.seconds, true);
        self.motion.rest = dodge.seconds + dodge.pause;
        self.out.sound(Sound::Whoosh, self.soles());
        true
    }

    fn rush(&mut self, way: Vec3, seconds: f32, is_dodge: bool) {
        if let Some(vine) = self.motion.vine() {
            self.leave(vine, Vec3::ZERO);
        }
        self.splash(way);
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
                let rope = &mut self.ropes.all[vine];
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
            // Whoever stands before a person and fights there does not turn back to her between two blows. Whoever strikes on the way to her
            // still wants to get there, and stops before her.
            if self.motion.goal.is_none() {
                self.visit(None);
            }
            self.turn_to(facing);
        }
        self.motion.has_faced = self.facing.is_some();
        climbing
    }

    fn turn_to(&mut self, direction: Vec3) {
        self.body.turn_to(direction, self.tuning.run.turn * STEP_SECONDS);
    }

    /// On foot he looks where he runs, or at the person before whom he stands. Not while he strikes or casts at somebody: then [`Self::go`]
    /// turns him there, and a second turn in the same step would only take that one back. Nor in the one step that lies between two blows
    /// of a combination.
    fn look_to(&mut self, direction: Vec3) {
        if self.facing.is_none() && !self.motion.has_faced {
            self.turn_to(direction);
        }
    }

    fn run(&mut self) {
        let run = &self.tuning.run;
        let depth = self.surface().map_or(0.0, |surface| surface.y - self.soles().y);
        let top = run.speed * self.vigour * self.tuning.wade.pace(depth);
        let wish = match self.keys() {
            _ if self.motion.halt > 0.0 => Vec3::ZERO,
            Some(go) => {
                self.give_up();
                self.visit(None);
                let wish = self.steer(go) * top;
                if self.motion.has_flown {
                    self.stay_up(wish)
                } else {
                    wish
                }
            }
            None => {
                if self.motion.around.take().is_some() {
                    self.motion.walk.clear();
                }
                self.motion.caught = 0.0;
                self.follow_way(top)
            }
        };
        // The leap to a vine has begun.
        if self.motion.mode != Mode::Foot {
            return self.go_on();
        }
        let is_slower = wish.length_squared() < self.motion.pace.length_squared();
        let most = STEP_SECONDS * if is_slower { run.stop } else { run.start };
        self.motion.pace += (wish - self.motion.pace).clamp_length_max(most);
        let before = self.soles();
        let wish = self.motion.pace + self.motion.shove;
        let wish = ts_traversal::around(&self.body.mover, self.others, wish, run.yields);
        self.body.mover.walk(self.solids, self.nearby, wish);
        if let Some(course) = self.motion.course() {
            self.look_to(course);
        } else if let Some(way) = self.person.map(|person| person - self.soles())
            && way.length() < self.tuning.near.talk
        {
            self.look_to(way);
        }
        let gone = flat(self.soles() - before).length();
        if self.keys().is_some() && gone < 0.35 * self.motion.pace.length() * STEP_SECONDS {
            self.motion.caught += STEP_SECONDS;
        } else {
            self.motion.caught = 0.0;
        }
        if self.is_on_ground() {
            self.motion.firm = self.soles();
            self.motion.highest = self.soles().y;
            self.motion.stride += gone;
            if self.motion.stride > run.stride {
                self.motion.stride = 0.0;
                self.out.sound(Sound::Step, self.soles());
                self.splash(Vec3::NEG_Y * self.tuning.wade.foot);
            }
        }
    }

    /// Whoever holds the keys, or a thumb on the stick, for a moment after he has landed does not want to run off the platform at once. He goes to
    /// the place of it that is nearest to where they lead, so what is left of his wish leads along its rim.
    fn stay_up(&mut self, wish: Vec3) -> Vec3 {
        /// Metres that he keeps from the rim. A little less already counts as a drop.
        const KEEPS: f32 = ts_nav::RIM + 0.02;
        let soles = self.soles();
        let Some(floor) = self.platform_at(soles) else {
            return wish;
        };
        // With the way that it takes him to stop.
        let speed = self.motion.pace.length().max(wish.length());
        let seconds = 0.5 * speed / self.tuning.run.stop + 2.0 * STEP_SECONDS;
        let is_firm = |way: Vec3| self.ways.level(self.solids, soles + way, way.length()).is_some();
        let wish = if is_firm(wish * seconds) {
            wish
        } else {
            let end = flat(soles + wish * seconds - floor.center).clamp_length_max(floor.radius - KEEPS);
            let way = floor.center + end - soles;
            if is_firm(way) { flat(way) / seconds } else { Vec3::ZERO }
        };
        // He has come down right before the rim, with all his momentum.
        if !is_firm(self.motion.pace * 2.0 * STEP_SECONDS) {
            self.motion.pace = Vec3::ZERO;
        }
        wish
    }

    /// Where the keys lead. Between a trunk and its root nobody gets on in his direction: then the hero goes around by himself, until
    /// the way ahead is open again or the keys lead somewhere else.
    fn steer(&mut self, go: Vec3) -> Vec3 {
        /// Cosine of the angle by which the keys may turn meanwhile. The camera turns after him.
        const SAME: f32 = 0.5;
        let soles = self.soles();
        if let Some(began) = self.motion.around {
            let is_the_same = began.dot(go) > SAME * go.length();
            // As soon as the way ahead leads past everything, he takes it and does not turn back to where the way around ends.
            let ahead = go.normalize_or_zero();
            let end = self.motion.walk.end().unwrap_or(soles);
            let far = flat(end - soles).dot(ahead).max(1.0);
            if is_the_same
                && !self.ways.is_clear(self.solids, soles, soles + ahead * far)
                && let Some((way, left)) = self.motion.walk.ahead(soles)
                && left > 0.3
                && self.motion.walk.idle() < self.tuning.run.caught
            {
                return way.normalize_or_zero() * go.length();
            }
            self.motion.around = None;
            self.motion.walk.clear();
        }
        if self.motion.caught < self.tuning.run.caught || self.motion.searched < self.tuning.run.caught {
            return go;
        }
        (self.motion.caught, self.motion.searched) = (0.0, 0.0);
        if self.ways.around(self.solids, soles, go, &mut self.motion.walk.route) {
            self.motion.walk.begin();
            self.motion.around = Some(go.normalize_or_zero());
        }
        go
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
            Some(Goal::Vine(_) | Goal::Place(_) | Goal::Foe(_)) => {}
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
        let Some((way, mut left)) = self.motion.walk.ahead(soles) else {
            self.give_up();
            return Vec3::ZERO;
        };
        if let (Some(person), None) = (self.person, vine) {
            // By the way that is left, too: if that is longer, something stands between the two.
            let gap = left.max(flat(person - soles).length());
            left = left.min(gap - self.tuning.near.beside);
        }
        // Around a trunk the way to somebody who moves also gets longer for a moment.
        let patience = if self.motion.pursues() {
            self.tuning.chase.patience
        } else {
            PATIENCE
        };
        let is_stuck = self.motion.walk.idle() > patience;
        if left > THERE && !is_stuck {
            let brake = (1.4 * self.tuning.run.stop * left).sqrt();
            return self.past(way) * top.min(brake).min(left / STEP_SECONDS);
        }
        if let Some(vine) = vine
            && left < 0.3
            && self.comes_back(vine)
            && self.motion.walk.idle() < self.tuning.leap.waits
        {
            self.look_to(flat(self.ropes.all[vine].tip - soles));
            return Vec3::ZERO;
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

    /// Direction in which the hero gets on along his way, whose next corner is `way` from here. [`Ways`] knows nothing of the people who
    /// stand there: past the first one he goes straight on the side where the way leads, or on the other one if only that leads on.
    fn past(&self, way: Vec3) -> Vec3 {
        /// What he leaves free between them, and how much of that may be missing.
        const ROOM: f32 = 0.12;
        const LESS: f32 = 0.04;
        let (own, soles, ahead) = (&self.body.mover, self.soles(), way.normalize_or_zero());
        let end = self.motion.walk.end().unwrap_or(soles);
        let first = |direction: Vec3, far: f32| {
            let met = self.people.iter().filter_map(|person| {
                let room = own.shape.radius + person.shape.radius + ROOM;
                let to = flat(person.feet - soles);
                let along = to.dot(direction);
                let is_level = (person.feet.y - soles.y).abs() < own.shape.height;
                // Before the one to whom the way leads he only stops.
                let is_on_the_way = is_level && along > 0.0 && flat(end - person.feet).length() > room;
                let gap = (to - direction * along.min(far)).length();
                (is_on_the_way && gap < room - LESS).then_some((along, to, room))
            });
            met.min_by(|one, other| one.0.total_cmp(&other.0))
        };
        let Some((_, to, room)) = first(ahead, way.length()) else {
            return ahead;
        };
        // Both lines that just touch the circle around him.
        let far = to.length().max(room);
        let (straight, sine) = (to.normalize_or(ahead), room / far);
        let cosine = (1.0 - sine * sine).sqrt();
        let right = |of: Vec3| Vec3::new(-of.z, 0.0, of.x);
        let line = |side: f32| straight * cosine + right(straight) * side * sine;
        let place = |way: Vec3| pointer::below(self.solids, soles + way);
        let is_clear = |from: Vec3, to: Vec3| self.ways.is_clear(self.solids, from, to);
        let begins = |side: &f32| is_clear(soles, place(line(*side) * far)) && first(line(*side), far).is_none();
        // By him, and from there to the corner: a trunk behind him may leave no room between the two. Seen from the front both sides look
        // the same, and whoever finds out only beside him turns back and forth.
        let leads_on = |side: &f32| {
            let beside = place(to + right(ahead) * *side * room);
            is_clear(place(line(*side) * far), beside) && is_clear(beside, place(way))
        };
        let side = if straight.x * ahead.z < straight.z * ahead.x {
            -1.0
        } else {
            1.0
        };
        let sides = [side, -side];
        let whole = sides.into_iter().find(|side| begins(side) && leads_on(side));
        // If neither leads on he tries how far he gets, but does not turn back for that.
        let piece = || {
            sides
                .into_iter()
                .find(|side| begins(side) && line(*side).dot(ahead) > 0.0)
        };
        whole.or_else(piece).map_or(ahead, line)
    }

    /// Leaps to a vine or begins to climb it as soon as it is in reach. Returns whether that has happened.
    fn reach_for(&mut self, vine: usize) -> bool {
        let (soles, hands) = (self.soles(), self.hands());
        let end = self.motion.walk.end();
        let is_at_end = end.is_some_and(|end| flat(end - soles).length() < 0.3);
        let way = flat(self.ropes.all[vine].tip - soles);
        if self.vines.0[vine].is_ladder {
            if way.length() < self.tuning.climb.beside || (is_at_end && way.length() < 2.0) {
                self.begin_climb(vine);
                return true;
            }
            return false;
        }
        if way.length() > self.tuning.leap.best && !is_at_end {
            return false;
        }
        match leap(hands, &self.ropes.all[vine], self.tuning) {
            Some(flight) if is_free(self.solids, self.nearby, soles, flight, self.tuning.gravity) => {
                self.leap_to(vine, flight);
                true
            }
            _ => false,
        }
    }

    /// Whether a vine still sways and will be within reach again.
    fn comes_back(&self, vine: usize) -> bool {
        let rope = &self.ropes.all[vine];
        let is_far = flat(rope.anchor - self.soles()).length() > self.tuning.leap.reach;
        !is_far && !rope.is_at_rest() && !self.vines.0[vine].is_ladder
    }

    /// In the air without a plan. The hero can steer a little.
    fn fall(&mut self) {
        let wish = match (self.keys(), self.motion.goal) {
            (Some(go), _) => go * self.tuning.run.speed * self.vigour,
            (None, Some(Goal::Down(place))) => flat(place - self.soles()).clamp_length_max(self.tuning.run.speed),
            _ => Vec3::ZERO,
        };
        // Beside the people of the village, and not on them.
        let velocity = self.around_people(self.body.mover.velocity);
        self.body.mover.velocity = velocity;
        self.body.mover.walk(self.solids, self.nearby, wish);
        self.touch_down(velocity);
        if !self.is_on_ground() {
            self.pull_up(if wish == Vec3::ZERO { flat(velocity) } else { wish });
        }
    }

    /// What is left of a velocity, so that he does not get into somebody of the village.
    fn around_people(&self, velocity: Vec3) -> Vec3 {
        ts_traversal::around(&self.body.mover, self.people, velocity, self.tuning.run.yields)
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
            self.motion.has_flown = true;
        }
        self.motion.mode = Mode::Foot;
        self.motion.highest = soles.y;
        self.motion.firm = soles;
        // A landing keeps the momentum over the ground, and running takes over from there.
        self.motion.pace = flat(velocity).clamp_length_max(self.tuning.run.speed);
        self.motion.stride = 0.0;
        if fall > 0.4 {
            self.out.sound(Sound::Land, soles);
            // Under water there is no dust. It has splashed already.
            if self.surface().is_none() {
                self.out
                    .burst(Effect::Dust, soles, Vec3::Y * (0.3 + 0.15 * fall).min(1.5));
            }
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

    /// Throws up the water in which he is. Whatever gets into it there has this velocity.
    fn splash(&mut self, velocity: Vec3) {
        if let Some(surface) = self.surface() {
            self.out.burst(Effect::Splash, surface, velocity);
        }
    }

    /// In the air or in a roll he has got from `before` to where he is now. If that was into water, it splashes.
    fn fall_in(&mut self, before: Vec3, velocity: Vec3) {
        let wet = self.tuning.wade.wet;
        if self.surface().is_some_and(|surface| surface.y - before.y <= wet) {
            self.splash(velocity);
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
            (Some(Goal::Vine(other)), _) => self.ropes.all[other].tip,
            (Some(Goal::Place(place) | Goal::Down(place)), _) => place,
            (Some(Goal::Foe(_)) | None, Some(ray)) => pointer::place(ray, self.solids, self.nearby).place,
            (Some(Goal::Foe(_)) | None, None) => return Vec3::ZERO,
        };
        let way = flat(place - self.ropes.all[vine].anchor);
        if way.length() > NEAR {
            way.normalize()
        } else {
            Vec3::ZERO
        }
    }

    fn swing(&mut self, vine: usize, mut slack: Settling) {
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
        let rope = &mut self.ropes.all[vine];
        let rose = rope.velocity.y;
        rope.step(gravity, push_towards(rope, wish * self.vigour, gravity, tuning));
        slack.step(tuning.settle);
        let from = self.body.mover.feet + Vec3::Y * HIPS;
        let path = rope.tip + slack.off - hold + Vec3::Y * HIPS - from;
        if let Some(hit) = self.solids.cast(self.nearby, from, path, WIDTH) {
            let stopped = from + path * hit.time - Vec3::Y * HIPS + hold - slack.off;
            let into = rope.velocity.dot(hit.normal).min(0.0);
            rope.move_to(stopped, rope.velocity - hit.normal * (into * (1.0 + BOUNCE)));
        }
        let (tip, velocity, down) = (rope.tip, rope.velocity, rope.down());
        let mover = &mut self.body.mover;
        (mover.feet, mover.velocity, mover.ground) = (tip + slack.off - hold, velocity + slack.speed, None);
        // It is drawn longer while it gives way.
        self.vines.0[vine].tip = tip + down * slack.off.dot(down).max(0.0);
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
        /// Where to land on a platform, as the hero sees it: near, to the sides, and not at the trunk in the middle.
        const PLACES: [(f32, f32); 5] = [(0.7, 0.0), (0.5, 0.5), (0.5, -0.5), (0.0, 0.7), (0.0, -0.7)];
        const SHORTEST: u32 = 15;
        const LONGEST: u32 = 110;
        let (soles, hands, gravity) = (self.soles(), self.hands(), self.tuning.gravity);
        let velocity = push_off(self.ropes.all[held].velocity, &self.tuning.swing);
        let most = self.motion.moment.most(self.help, self.tuning);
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
                let mut rope = self.ropes.all[vine];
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
        if !self.motion.moment.is_now(best.map(|(_, change)| change), self.tuning) {
            return false;
        }
        let Some((flight, _)) = best else { return false };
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
        /// A trunk that is farther away has nothing to do with the ladder.
        const BESIDE: f32 = 2.0;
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
        let around = Vec3::splat(BESIDE);
        let trunks = self.solids.capsules_in(middle - around, middle + around).map(|trunk| {
            let (a, along) = (trunk.segment.a, trunk.segment.b - trunk.segment.a);
            let share = (middle - a).dot(along) / along.length_squared();
            let away = middle - (a + along * share.clamp(0.0, 1.0));
            (away.length() - trunk.radius, flat(away))
        });
        let trunk = trunks.min_by(|one, other| one.0.total_cmp(&other.0));
        let out = trunk
            .filter(|(gap, _)| *gap < BESIDE)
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
        self.motion.anchor = ladder.anchor;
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
        self.motion.done = Some((vine, self.soles()));
        0.0
    }

    /// The body has got from `before` to where it is now. What of that was a step up or down is shown as a glide.
    fn show_soles(&mut self, before: Vec3, was_on_ground: bool) {
        let mut soles = self.motion.soles[1];
        if was_on_ground && self.is_on_ground() {
            let (rose, slope) = (self.soles().y - before.y, self.body.mover.velocity.y);
            let (soon, room) = (self.step_ahead(), self.room_below());
            soles.step(rose, slope, soon, room, &self.tuning.run.glide);
        } else {
            soles.fly(&self.tuning.run.glide);
        }
        self.motion.soles = [self.motion.soles[1], soles];
    }

    /// How much higher than on its slope the body will be in a moment, because a root or a stone lies on its way.
    fn step_ahead(&mut self) -> f32 {
        /// Lower ones are not worth it.
        const LOW: f32 = 0.04;
        let mover = &self.body.mover;
        let (velocity, high, wide) = (mover.velocity, mover.shape.step, mover.shape.radius);
        let way = velocity * self.tuning.run.glide.ahead;
        if flat(way).length() < 0.1 {
            return 0.0;
        }
        // From where a body that has just got onto a step would be, down to where this one is.
        let from = mover.feet + way + Vec3::Y * (high + wide);
        let free = self.solids.probe(self.nearby, from, Vec3::NEG_Y * high, wide);
        let rise = high - free;
        // With no room at all it is a trunk, and he will not get up there.
        if (LOW..high - 0.01).contains(&rise) { rise } else { 0.0 }
    }

    /// How far the solid ground below the middle of the body is under its soles. Beside a root or a stone that is much.
    fn room_below(&mut self) -> f32 {
        const UP: f32 = 0.6;
        const DOWN: f32 = 0.6;
        const THIN: f32 = 0.02;
        let from = self.soles() + Vec3::Y * UP;
        let gap = self.solids.probe(self.nearby, from, Vec3::NEG_Y * (UP + DOWN), THIN) + THIN - UP;
        // On a slope the soles are shown below the lowest point of the body.
        let shape = self.body.mover.shape;
        let sink = self.body.mover.ground.map_or(0.0, |ground| {
            (shape.radius + shape.skin) / ground.normal.y - shape.radius
        });
        gap - sink
    }

    fn rush_on(&mut self, way: Vec3, left: f32, seconds: f32, is_dodge: bool) {
        // A roll begins fast and ends slowly. On average both are as fast as asked for.
        let mut velocity = if is_dodge {
            way * (0.6 + 0.8 * left / seconds)
        } else {
            way
        };
        velocity = self.around_people(velocity);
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
