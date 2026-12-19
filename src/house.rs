//! Inside a house: the living room, the tree, and whoever's awake. Plain
//! logic; the play screen turns events into sound.
//!
//! Meters. You come out of the fireplace at the back wall facing into the
//! room: x is to your right, y is ahead.

use crate::rng::Rng;
use crate::words;

/// Walking speed at full stick.
pub const WALK: f64 = 2.2;
/// Close enough to reach something.
pub const REACH: f64 = 1.0;
pub const HALF_WIDTH: f64 = 5.0;
pub const DEPTH: f64 = 8.0;
/// How far you walk between footsteps.
pub const STRIDE: f64 = 0.6;
/// Below this the stick counts as still.
pub const STILL: f64 = 0.25;
pub const FIREPLACE: (f64, f64) = (0.0, 0.0);
pub const STAIRS: (f64, f64) = (HALF_WIDTH, 4.0);
/// The fireplace is big; you can reach it from a little further off.
pub const FIREPLACE_REACH: f64 = REACH + 0.3;
/// Step closer than this to the cat's middle and you're on its tail.
pub const CAT_RADIUS: f64 = 0.7;
/// The cat stays at least this far off the straight walk tree to fireplace.
const CAT_CLEAR_OF_PATH: f64 = 1.5;
/// "The cat's close" when you come this near its edge...
const CAT_WARN: f64 = 1.7;
/// ...and again only after you've been this far from it.
const CAT_REARM: f64 = 2.5;
/// A walking cat stops before its edge comes this close to you. Only you
/// can close the rest of the gap.
pub const CAT_KEEP_CLEAR: f64 = 0.5;
/// Padding speed, m/s: easiest night, and difficulty 10 on.
const CAT_SPEED: (f64, f64) = (0.6, 0.8);
/// Chance a nap ends with the cat coming after you: easiest, hardest.
const CAT_STALK_CHANCE: (f64, f64) = (0.25, 0.45);
/// At most this many times a house, and never again once it's swatted you.
const CAT_STALKS_PER_HOUSE: u32 = 1;
/// After a swat it's bolting: you can't step on it for this long.
const CAT_BOLT_GRACE: f64 = 1.5;
/// Stalking speed: slower than you walk, so you can lead it away.
pub const CAT_STALK_SPEED: (f64, f64) = (0.9, 1.2);
/// How long it keeps after you before it loses interest.
const CAT_STALK_SECONDS: f64 = 4.5;
/// Its edge this close and it crouches to pounce...
const CAT_CROUCH: f64 = 0.5;
/// ...for this long, then swats if you're still within this.
const CAT_WINDUP: f64 = 0.7;
const CAT_SWAT_REACH: f64 = 0.9;
/// After a swat it bolts this fast to somewhere else.
const CAT_BOLT: f64 = 2.0;
/// Nap length range, seconds, on the easiest night...
const CAT_REST_EASY: (f64, f64) = (6.0, 10.0);
/// ...and from difficulty 10 on.
const CAT_REST_HARD: (f64, f64) = (3.0, 5.0);
/// How long it naps when you first come down the chimney.
const CAT_FIRST_REST: (f64, f64) = (2.0, 3.0);
/// The first time it wakes up, it usually comes straight for you.
const CAT_FIRST_STALK: f64 = 0.75;
/// Chance its next spot is underfoot rather than anywhere: easiest, hardest.
const CAT_UNDERFOOT: (f64, f64) = (0.3, 0.7);
/// An underfoot spot is this far ahead of you toward where you're going...
const CAT_AHEAD: (f64, f64) = (1.5, 2.5);
/// ...and at most this far to either side of the straight line there.
const CAT_ASIDE: f64 = 0.4;
/// The cat's middle stays this far from the walls.
const CAT_WALL: f64 = 0.7;
/// Where the cat's middle may stop: this far from the tree, so you can
/// always reach it from the side you're on...
pub const CAT_TREE_CLEAR: f64 = REACH + CAT_RADIUS + 0.3;
/// ...this far from the fireplace...
pub const CAT_FIRE_CLEAR: f64 = FIREPLACE_REACH + CAT_RADIUS + 0.3;
/// ...and this far from the cookies.
pub const CAT_PLATE_CLEAR: f64 = REACH + CAT_RADIUS + 0.5;
/// Move this far past reach before "at the tree" can be said again.
const REARM_BEYOND_REACH: f64 = 1.0;
/// Press the button this close to reach of the tree and you're told where it is.
const ALMOST_REACH: f64 = 2.0;
/// How long footsteps last.
const STEPS_SECONDS: f64 = 3.5;
/// A grown-up coming down the stairs: this long till they're in the room,
/// on the easiest night and from difficulty 10 on.
const COMING_SECONDS: (f64, f64) = (9.0, 6.5);
/// Then they stand there looking around this long.
const LOOK_SECONDS: f64 = 3.0;
/// Stand this close to a corner and you're hiding in it.
pub const CORNER_REACH: f64 = 2.0;
/// The room's four corners.
pub const CORNERS: [(f64, f64); 4] = [(-HALF_WIDTH, 0.0), (HALF_WIDTH, 0.0), (-HALF_WIDTH, DEPTH), (HALF_WIDTH, DEPTH)];
/// One order at a time: the dog and the stairs keep this gap between them.
const ORDER_GAP: f64 = 3.0;
/// How long you hold the action button to set one present down.
pub const PLACE_SECONDS: f64 = 1.2;

/// How long you get to stop moving once footsteps start: 1.1 s on the
/// easiest night, down to 0.7 s from difficulty 10 on.
pub fn steps_grace(difficulty: f64) -> f64 {
    let t = (difficulty / 10.0).clamp(0.0, 1.0);
    1.1 - 0.4 * t
}

/// From `range.0` at 0 to `range.1` at 1.
fn lerp(range: (f64, f64), t: f64) -> f64 {
    range.0 + (range.1 - range.0) * t
}

/// Footsteps to cover `d` meters, the way Tab counts them.
fn steps_for(d: f64) -> u32 {
    (d / STRIDE).round().max(0.0) as u32
}

/// "1 step", "4 steps".
fn count_steps(n: u32) -> String {
    if n == 1 {
        "1 step".into()
    } else {
        format!("{n} steps")
    }
}

/// Shortest distance from `p` to the segment `a`-`b`.
fn to_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let len2 = vx * vx + vy * vy;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * vx + (p.1 - a.1) * vy) / len2).clamp(0.0, 1.0)
    };
    (p.0 - (a.0 + vx * t)).hypot(p.1 - (a.1 + vy * t))
}

/// What's in a house. `Plan::random` for a real night; practice builds
/// its own, one new thing per lesson.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub presents: u32,
    pub dog: bool,
    pub cat: bool,
    pub steps: bool,
    pub cookies: bool,
}

impl Plan {
    pub fn random(rng: &mut Rng, difficulty: f64) -> Plan {
        let most = 1 + ((difficulty / 2.0) as usize).min(2);
        Plan {
            presents: if difficulty < 1.5 { 1 } else { 1 + rng.below(most) as u32 },
            // Rarer late on: a long night shouldn't refill itself.
            cookies: rng.chance((0.6 - (difficulty - 8.0).max(0.0) * 0.03).max(0.25)),
            cat: rng.chance((0.3 + difficulty * 0.04).min(0.7)),
            dog: rng.chance((0.35 + difficulty * 0.05).min(0.8)),
            steps: rng.chance((0.25 + difficulty * 0.06).min(0.8)),
        }
        .at_most_two(rng)
    }

    /// Dog, cat and stairs: never all three in one house. One of them
    /// stays home, picked at random.
    fn at_most_two(mut self, rng: &mut Rng) -> Plan {
        if self.dog && self.cat && self.steps {
            match rng.below(3) {
                0 => self.dog = false,
                1 => self.cat = false,
                _ => self.steps = false,
            }
        }
        self
    }

    pub fn empty() -> Plan {
        Plan { presents: 1, dog: false, cat: false, steps: false, cookies: false }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Walk {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HouseEvent {
    Step,
    Wall,
    AtTree,
    AtCookies,
    AtFireplace,
    PlacingStart,
    PlacingStopped,
    Placed { left: u32 },
    /// The action button, close to the tree but not quite there: how many
    /// steps and which o'clock, the same numbers Tab would give.
    Almost { steps: u32, clock: u32 },
    NothingHere,
    StillHavePresent,
    Ate,
    Leave,
    /// You're about to step on the cat. Once per approach.
    CatClose,
    /// The cat gets up and pads off somewhere new; `Room::cat_pos` follows
    /// it each frame till it settles again.
    CatMoves,
    /// The cat's coming after you.
    CatStalks,
    /// It's right there and about to pounce: step away now.
    CatCrouch,
    /// You stepped clear of the pounce.
    CatMissed,
    /// It chased you and lost interest.
    CatGaveUp,
    /// It caught up and swatted you.
    CatSwat,
    CatYowl,
    DogGrowl,
    DogFed,
    DogBark,
    StepsStart { kid: bool },
    /// A grown-up reached the room and you're hiding in a corner.
    LookingAround,
    /// You just got into a corner while someone's coming.
    InCorner,
    StepsGone,
    Caught { kid: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dog {
    pub x: f64,
    pub y: f64,
    wake_in: f64,
    growl_left: Option<f64>,
    pub settled: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Steps {
    start_in: f64,
    /// The kid: seconds of freezing left. A grown-up: seconds till
    /// they're in the room.
    left: Option<f64>,
    kid: bool,
    done: bool,
    /// A grown-up in the room looking around, seconds left.
    looking: Option<f64>,
    /// How long a grown-up takes on the stairs, for the sound.
    coming: f64,
}

/// What the cat's up to. Where it is lives in `Room::cat`.
struct CatMind {
    /// Seconds left of its nap. Counts down only while it's resting.
    rest: f64,
    /// Where it's padding to, while it walks.
    goal: Option<(f64, f64)>,
    speed: f64,
    /// Seconds left of coming after you.
    stalk: f64,
    /// It ever comes after you at all.
    stalks: bool,
    /// Times it's come after you in this house.
    stalked: u32,
    /// It hasn't woken up yet in this house.
    first_wake: bool,
    /// Crouched to pounce, seconds left.
    windup: Option<f64>,
    /// Seconds it can't be stepped on, bolting after a swat.
    grace: f64,
    rng: Rng,
}

pub struct Room {
    pub x: f64,
    pub y: f64,
    pub tree: (f64, f64),
    pub cookies: Option<(f64, f64)>,
    /// Where the cat is right now; it moves. Gone once you step on it.
    pub cat: Option<(f64, f64)>,
    cat_mind: CatMind,
    pub dog: Option<Dog>,
    steps: Option<Steps>,
    /// Every present is under the tree.
    pub placed: bool,
    pub presents: u32,
    pub left: u32,
    placing: Option<f64>,
    /// No heart lost in here.
    pub clean: bool,
    pub present: &'static str,
    stride: f64,
    wall_cd: f64,
    /// Ready to say "at the tree" (cookies, fireplace) next time you reach it.
    armed: Armed,
    /// Ready to warn about the cat.
    cat_armed: bool,
    /// The cat's edge from you last frame: warn only while it's closing.
    cat_edge_was: f64,
    /// Seconds left of quiet after the footsteps end, before the dog may growl.
    steps_gap: f64,
    /// You were in a corner last step.
    was_in_corner: bool,
    /// Seconds left of quiet after the growl ends, before footsteps may start.
    dog_gap: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Armed {
    tree: bool,
    cookies: bool,
    fireplace: bool,
}

impl Room {
    pub fn new(rng: &mut Rng, difficulty: f64) -> Room {
        let plan = Plan::random(rng, difficulty);
        Room::with_plan(rng, plan)
    }

    pub fn with_plan(rng: &mut Rng, plan: Plan) -> Room {
        let tree = (rng.range(-4.0, 4.0), rng.range(5.0, 7.5));
        let cookies = plan
            .cookies
            .then(|| (rng.range(-4.0, 4.0), rng.range(2.0, 4.0)));
        let cat = plan.cat.then(|| Self::place_cat(rng, tree, cookies));
        let dog = plan.dog.then(|| Dog {
            x: rng.sign() * rng.range(3.5, 4.5),
            y: rng.range(1.0, 7.0),
            wake_in: rng.range(2.0, 6.0),
            growl_left: None,
            settled: false,
        });
        let steps = plan.steps.then(|| Steps {
            start_in: rng.range(3.0, 9.0),
            left: None,
            kid: rng.chance(0.5),
            done: false,
            looking: None,
            coming: COMING_SECONDS.0,
        });
        let mut cat_rng = Rng::new(rng.next_u64());
        let cat_mind = CatMind {
            rest: cat_rng.range(CAT_FIRST_REST.0, CAT_FIRST_REST.1),
            goal: None,
            speed: CAT_SPEED.0,
            stalk: 0.0,
            stalks: true,
            stalked: 0,
            first_wake: true,
            windup: None,
            grace: 0.0,
            rng: cat_rng,
        };
        Room {
            x: 0.0,
            y: 0.6,
            tree,
            cookies,
            cat,
            cat_mind,
            dog,
            steps,
            placed: false,
            presents: plan.presents.max(1),
            left: plan.presents.max(1),
            placing: None,
            clean: true,
            present: words::PRESENTS[rng.below(words::PRESENTS.len())],
            stride: 0.0,
            wall_cd: 0.0,
            armed: Armed { tree: true, cookies: true, fireplace: true },
            cat_armed: true,
            cat_edge_was: f64::MAX,
            steps_gap: 0.0,
            was_in_corner: false,
            dog_gap: 0.0,
        }
    }

    /// Somewhere off the walk between the tree and the fireplace, clear of
    /// the cookies and of where you climb in.
    fn place_cat(rng: &mut Rng, tree: (f64, f64), cookies: Option<(f64, f64)>) -> (f64, f64) {
        let start = (0.0, 0.6);
        // How far a spot is inside every rule; positive means it fits.
        let fit = |p: (f64, f64)| {
            let path = to_segment(p, tree, FIREPLACE) - CAT_CLEAR_OF_PATH;
            let door = (p.0 - start.0).hypot(p.1 - start.1) - (CAT_RADIUS + CAT_REARM + 0.3);
            let plate = cookies.map_or(f64::MAX, |c| (p.0 - c.0).hypot(p.1 - c.1) - CAT_PLATE_CLEAR);
            let near_tree = (p.0 - tree.0).hypot(p.1 - tree.1) - CAT_TREE_CLEAR;
            path.min(door).min(plate).min(near_tree)
        };
        let mut best = (0.0, 0.0);
        let mut best_fit = f64::MIN;
        for _ in 0..200 {
            let p = (rng.range(-HALF_WIDTH + CAT_WALL, HALF_WIDTH - CAT_WALL), rng.range(1.5, DEPTH - CAT_WALL));
            let f = fit(p);
            if f >= 0.0 {
                return p;
            }
            if f > best_fit {
                best = p;
                best_fit = f;
            }
        }
        best
    }

    /// How long a growl gives you to toss the treat.
    fn growl_window(difficulty: f64) -> f64 {
        (2.6 - difficulty * 0.05).max(1.6)
    }

    pub fn distance(&self, p: (f64, f64)) -> f64 {
        (p.0 - self.x).hypot(p.1 - self.y)
    }

    /// Degrees clockwise from straight ahead.
    pub fn bearing(&self, p: (f64, f64)) -> f64 {
        (p.0 - self.x).atan2(p.1 - self.y).to_degrees()
    }

    pub fn footsteps_on(&self) -> bool {
        self.steps.as_ref().is_some_and(|s| s.left.is_some() || s.looking.is_some())
    }

    /// A grown-up on the way down: how far along, 0 to 1.
    pub fn coming(&self) -> Option<f64> {
        let s = self.steps.as_ref()?;
        if s.kid || s.looking.is_some() {
            return None;
        }
        s.left.map(|left| (1.0 - left / s.coming).clamp(0.0, 1.0))
    }

    /// Somebody's in the room looking around.
    pub fn looking(&self) -> bool {
        self.steps.as_ref().is_some_and(|s| s.looking.is_some())
    }

    /// In one of the corners, out of sight.
    pub fn in_corner(&self) -> bool {
        CORNERS.iter().any(|&c| self.distance(c) < CORNER_REACH)
    }


    pub fn growling(&self) -> bool {
        self.dog.as_ref().is_some_and(|d| d.growl_left.is_some())
    }

    /// Where the cat is this frame, if there's one still about.
    pub fn cat_pos(&self) -> Option<(f64, f64)> {
        self.cat
    }

    /// How far the cat's edge is from you, if there's a cat.
    pub fn cat_edge(&self) -> Option<f64> {
        self.cat.map(|c| self.distance(c) - CAT_RADIUS)
    }

    /// The cat is coming after you.
    pub fn cat_stalking(&self) -> bool {
        self.cat_mind.stalk > 0.0
    }

    /// The cat is up and padding somewhere, not napping.
    #[cfg(test)]
    pub fn cat_walking(&self) -> bool {
        self.cat.is_some() && self.cat_mind.goal.is_some()
    }

    /// The cat naps, then gets up and pads to a new spot: sometimes
    /// anywhere, often right across your way. It stops short of you, and
    /// stays off the tree, the fireplace and the plate.
    fn move_cat(&mut self, dt: f64, difficulty: f64, out: &mut Vec<HouseEvent>) {
        let Some(c) = self.cat else { return };
        let hard = (difficulty / 10.0).clamp(0.0, 1.0);
        if self.cat_mind.stalk > 0.0 {
            // Somebody coming downstairs scares it off.
            if self.footsteps_on() {
                self.cat_mind.stalk = 0.0;
                self.cat_mind.windup = None;
                self.cat_bolts(c, hard);
                return;
            }
            // Crouched: it pounces once the wind-up's done, and only gets
            // you if you're still in reach.
            if let Some(w) = &mut self.cat_mind.windup {
                *w -= dt;
                if *w > 0.0 {
                    return;
                }
                self.cat_mind.windup = None;
                if self.distance(c) - CAT_RADIUS < CAT_SWAT_REACH {
                    out.push(HouseEvent::CatSwat);
                    self.clean = false;
                    self.cat_mind.stalk = 0.0;
                    self.cat_mind.stalks = false;
                    self.cat_mind.grace = CAT_BOLT_GRACE;
                    self.cat_bolts(c, hard);
                    return;
                }
                // Missed: it gives up.
                self.cat_mind.stalk = 0.0;
                out.push(HouseEvent::CatMissed);
                self.cat_settles(hard);
                return;
            }
            self.cat_mind.stalk -= dt;
            let me = (self.x, self.y);
            let (dx, dy) = (me.0 - c.0, me.1 - c.1);
            let d = dx.hypot(dy).max(1e-6);
            let pace = self.cat_mind.speed * dt;
            let next = (
                (c.0 + dx / d * pace).clamp(-HALF_WIDTH + CAT_WALL, HALF_WIDTH - CAT_WALL),
                (c.1 + dy / d * pace).clamp(CAT_WALL, DEPTH - CAT_WALL),
            );
            self.cat = Some(next);
            if self.distance(next) - CAT_RADIUS < CAT_CROUCH {
                self.cat_mind.windup = Some(CAT_WINDUP);
                out.push(HouseEvent::CatCrouch);
            } else if self.cat_mind.stalk <= 0.0 {
                self.cat_mind.stalk = 0.0;
                out.push(HouseEvent::CatGaveUp);
                match self.pick_cat_goal(next, hard) {
                    Some(g) => {
                        self.cat_mind.goal = Some(g);
                        self.cat_mind.speed = lerp(CAT_SPEED, hard);
                    }
                    None => self.cat_settles(hard),
                }
            }
            return;
        }
        let Some(goal) = self.cat_mind.goal else {
            // One order at a time: it naps on through footsteps and growls.
            if self.footsteps_on() || self.growling() {
                return;
            }
            self.cat_mind.rest -= dt;
            if self.cat_mind.rest > 0.0 {
                return;
            }
            let more = self.cat_mind.stalks && self.cat_mind.stalked < CAT_STALKS_PER_HOUSE;
            let chance = if self.cat_mind.first_wake { CAT_FIRST_STALK } else { lerp(CAT_STALK_CHANCE, hard) };
            self.cat_mind.first_wake = false;
            if more && self.cat_mind.rng.chance(chance) {
                self.cat_mind.stalked += 1;
                self.cat_mind.stalk = CAT_STALK_SECONDS;
                self.cat_mind.speed = lerp(CAT_STALK_SPEED, hard);
                out.push(HouseEvent::CatStalks);
                return;
            }
            match self.pick_cat_goal(c, hard) {
                Some(g) => {
                    self.cat_mind.goal = Some(g);
                    self.cat_mind.speed = lerp(CAT_SPEED, hard);
                    out.push(HouseEvent::CatMoves);
                }
                None => self.cat_settles(hard),
            }
            return;
        };
        let (dx, dy) = (goal.0 - c.0, goal.1 - c.1);
        let d = dx.hypot(dy);
        let pace = self.cat_mind.speed * dt;
        let next = if d <= pace { goal } else { (c.0 + dx / d * pace, c.1 + dy / d * pace) };
        let gap = |p: (f64, f64)| self.distance(p) - CAT_RADIUS;
        if gap(next) < CAT_KEEP_CLEAR && gap(next) < gap(c) {
            // You're in the way: it sits down where it is.
            self.cat_settles(hard);
            return;
        }
        self.cat = Some(next);
        if next == goal {
            self.cat_settles(hard);
        }
    }

    /// Anywhere in the room the cat can stand, away from the walls.
    fn random_cat_spot(&mut self) -> (f64, f64) {
        (
            self.cat_mind.rng.range(-HALF_WIDTH + CAT_WALL, HALF_WIDTH - CAT_WALL),
            self.cat_mind.rng.range(CAT_WALL, DEPTH - CAT_WALL),
        )
    }

    /// After a swat: off somewhere well away from you, fast.
    fn cat_bolts(&mut self, c: (f64, f64), hard: f64) {
        for _ in 0..40 {
            let p = self.random_cat_spot();
            if self.distance(p) > 2.5 && self.cat_can_go(c, p) {
                self.cat_mind.goal = Some(p);
                self.cat_mind.speed = CAT_BOLT;
                return;
            }
        }
        self.cat_settles(hard);
    }

    fn cat_settles(&mut self, hard: f64) {
        let m = &mut self.cat_mind;
        m.goal = None;
        m.rest = m.rng.range(lerp((CAT_REST_EASY.0, CAT_REST_HARD.0), hard), lerp((CAT_REST_EASY.1, CAT_REST_HARD.1), hard));
    }

    /// Somewhere new for the cat, or `None` if nowhere fits right now.
    fn pick_cat_goal(&mut self, c: (f64, f64), hard: f64) -> Option<(f64, f64)> {
        let me = (self.x, self.y);
        let heading = if self.placed { FIREPLACE } else { self.tree };
        if self.cat_mind.rng.chance(lerp(CAT_UNDERFOOT, hard)) {
            // Underfoot: a little ahead of you, on the way to where you're going.
            let (dx, dy) = (heading.0 - me.0, heading.1 - me.1);
            let d = dx.hypot(dy);
            if d > 0.1 {
                let (ux, uy) = (dx / d, dy / d);
                for _ in 0..12 {
                    let ahead = self.cat_mind.rng.range(CAT_AHEAD.0, CAT_AHEAD.1);
                    let aside = self.cat_mind.rng.range(-CAT_ASIDE, CAT_ASIDE);
                    let p = (me.0 + ux * ahead - uy * aside, me.1 + uy * ahead + ux * aside);
                    if self.cat_can_go(c, p) {
                        return Some(p);
                    }
                }
            }
        }
        for _ in 0..40 {
            let p = self.random_cat_spot();
            let roomy = self.distance(p) - CAT_RADIUS >= CAT_KEEP_CLEAR + 0.7;
            if roomy && self.cat_can_go(c, p) {
                return Some(p);
            }
        }
        None
    }

    /// `p` is a fair place for the cat to stop, and the straight walk there
    /// from `c` never brings it nearer to you, the tree, the fireplace or
    /// the plate than the rules allow (or than it already is), so wherever
    /// it stops along the way is fair too.
    fn cat_can_go(&self, c: (f64, f64), p: (f64, f64)) -> bool {
        let inside = p.0.abs() <= HALF_WIDTH - CAT_WALL && p.1 >= CAT_WALL && p.1 <= DEPTH - CAT_WALL;
        let far_enough = (p.0 - c.0).hypot(p.1 - c.1) >= 0.8;
        let mut keep = vec![
            (self.tree, CAT_TREE_CLEAR),
            (FIREPLACE, CAT_FIRE_CLEAR),
            ((self.x, self.y), CAT_RADIUS + CAT_KEEP_CLEAR),
        ];
        if let Some(k) = self.cookies {
            keep.push((k, CAT_PLATE_CLEAR));
        }
        inside
            && far_enough
            && keep.iter().all(|&(q, clear)| {
                let now = (q.0 - c.0).hypot(q.1 - c.1);
                to_segment(q, c, p) >= clear.min(now) - 1e-9 && (q.0 - p.0).hypot(q.1 - p.1) >= clear
            })
    }

    /// `holding`: the action button is down, setting presents out.
    pub fn step(&mut self, walk: Walk, holding: bool, dt: f64, difficulty: f64) -> Vec<HouseEvent> {
        let mut out = Vec::new();
        self.wall_cd = (self.wall_cd - dt).max(0.0);
        let walking = walk.x.hypot(walk.y) > STILL;
        let was_at = (self.x, self.y);

        // Walking, and the walls.
        if walking {
            let len = walk.x.hypot(walk.y).max(1.0);
            let (nx, ny) = (
                self.x + walk.x / len * WALK * dt,
                self.y + walk.y / len * WALK * dt,
            );
            let cx = nx.clamp(-HALF_WIDTH + 0.3, HALF_WIDTH - 0.3);
            let cy = ny.clamp(0.3, DEPTH - 0.3);
            if (cx != nx || cy != ny) && self.wall_cd == 0.0 {
                self.wall_cd = 0.8;
                out.push(HouseEvent::Wall);
            }
            self.stride += (cx - self.x).hypot(cy - self.y);
            self.x = cx;
            self.y = cy;
            if self.stride >= STRIDE {
                self.stride = 0.0;
                out.push(HouseEvent::Step);
            }
        }

        // Pushing into a wall or a corner isn't moving: you're stood still
        // against it. Only going somewhere, or rustling presents, counts.
        let walking = (self.x - was_at.0).hypot(self.y - was_at.1) > 1e-6;
        // Rustling presents is as loud as walking.
        let moving = walking || self.placing.is_some();

        // Setting presents down, one per hold.
        if let Some(p) = &mut self.placing {
            let at_tree = (self.tree.0 - self.x).hypot(self.tree.1 - self.y) < REACH;
            if !holding || !at_tree {
                self.placing = None;
                out.push(HouseEvent::PlacingStopped);
            } else {
                *p += dt;
                if *p >= PLACE_SECONDS {
                    self.left -= 1;
                    out.push(HouseEvent::Placed { left: self.left });
                    if self.left == 0 {
                        self.placed = true;
                        self.placing = None;
                    } else {
                        *p = 0.0;
                    }
                }
            }
        }

        // What you're next to. Each one is said once per visit: wobbling at
        // the edge of reach doesn't say it again, walking well away does.
        let tree = (!self.placed).then_some(self.tree);
        let fire = self.placed.then_some(FIREPLACE);
        let spots = [
            (tree, REACH, HouseEvent::AtTree),
            (self.cookies, REACH, HouseEvent::AtCookies),
            (fire, FIREPLACE_REACH, HouseEvent::AtFireplace),
        ];
        let mut said = false;
        for (i, (spot, reach, event)) in spots.into_iter().enumerate() {
            let armed = match i {
                0 => &mut self.armed.tree,
                1 => &mut self.armed.cookies,
                _ => &mut self.armed.fireplace,
            };
            let Some(p) = spot else { continue };
            let d = (p.0 - self.x).hypot(p.1 - self.y);
            if d < reach {
                // The nearest-ranked thing in reach gets its say first.
                if *armed && !said {
                    *armed = false;
                    out.push(event);
                }
                said = true;
            } else if d > reach + REARM_BEYOND_REACH {
                *armed = true;
            }
        }

        // The cat: naps, pads somewhere new, and only then is it checked.
        self.move_cat(dt, difficulty, &mut out);
        self.cat_mind.grace = (self.cat_mind.grace - dt).max(0.0);
        if let Some(c) = self.cat {
            let edge = self.distance(c) - CAT_RADIUS;
            let stalking = self.cat_mind.stalk > 0.0;
            if self.cat_mind.grace > 0.0 || stalking {
                // Bolting off after a swat, or coming at you: walking into
                // it isn't stepping on it, it's the pounce that counts.
            } else if edge < 0.0 {
                self.cat = None;
                self.clean = false;
                out.push(HouseEvent::CatYowl);
            } else if edge < CAT_WARN && self.cat_armed && edge < self.cat_edge_was - 1e-6 {
                // Only while you're closing on it: walking away or standing
                // by doesn't need a warning.
                self.cat_armed = false;
                out.push(HouseEvent::CatClose);
            } else if edge > CAT_REARM {
                self.cat_armed = true;
            }
            self.cat_edge_was = edge;
        }

        // One order at a time: the dog and the stairs never overlap, and
        // each waits a moment after the other is done.
        self.steps_gap = (self.steps_gap - dt).max(0.0);
        self.dog_gap = (self.dog_gap - dt).max(0.0);

        // The dog.
        let window = Self::growl_window(difficulty);
        // One thing at a time: the dog waits for the stairs and for a cat
        // that's after you.
        let stairs_busy = self.footsteps_on() || self.steps_gap > 0.0 || self.cat_mind.stalk > 0.0;
        if let Some(d) = &mut self.dog {
            if !d.settled {
                match &mut d.growl_left {
                    None => {
                        d.wake_in -= dt;
                        if d.wake_in <= 0.0 && !stairs_busy {
                            d.growl_left = Some(window);
                            out.push(HouseEvent::DogGrowl);
                        }
                    }
                    Some(left) => {
                        *left -= dt;
                        if *left <= 0.0 {
                            d.growl_left = None;
                            d.settled = true;
                            self.clean = false;
                            self.dog_gap = ORDER_GAP;
                            out.push(HouseEvent::DogBark);
                        }
                    }
                }
            }
        }

        // The kid calls out: freeze till they go. A grown-up comes down
        // the stairs: be gone or hiding in a corner by the time they're in.
        let grace = steps_grace(difficulty);
        let dog_busy = self.growling() || self.dog_gap > 0.0;
        let hidden = self.in_corner();
        let was_hidden = std::mem::replace(&mut self.was_in_corner, hidden);
        if let Some(s) = &mut self.steps {
            if !s.done {
                if !s.kid && s.left.is_some() && hidden && !was_hidden {
                    out.push(HouseEvent::InCorner);
                }
                if let Some(look) = &mut s.looking {
                    *look -= dt;
                    if moving {
                        log::info!("caught moving while they looked around: walking {walking}, placing {}", self.placing.is_some());
                        s.done = true;
                        s.looking = None;
                        self.clean = false;
                        self.steps_gap = ORDER_GAP;
                        out.push(HouseEvent::Caught { kid: false });
                    } else if *look <= 0.0 {
                        s.done = true;
                        s.looking = None;
                        self.steps_gap = ORDER_GAP;
                        out.push(HouseEvent::StepsGone);
                        // Back out of the corner: "Tree." again when you get there.
                        self.armed = Armed { tree: true, cookies: true, fireplace: true };
                    }
                    return out;
                }
                match &mut s.left {
                    None => {
                        s.start_in -= dt;
                        if s.start_in <= 0.0 && !dog_busy {
                            s.coming = lerp(COMING_SECONDS, (difficulty / 10.0).clamp(0.0, 1.0));
                            s.left = Some(if s.kid { STEPS_SECONDS } else { s.coming });
                            out.push(HouseEvent::StepsStart { kid: s.kid });
                        }
                    }
                    Some(left) if !s.kid => {
                        *left -= dt;
                        if *left <= 0.0 {
                            s.left = None;
                            let corner = CORNERS.iter().map(|&c| (c.0 - self.x).hypot(c.1 - self.y)).fold(f64::MAX, f64::min);
                            log::info!(
                                "grown-up reached the room: you at ({:.1}, {:.1}), {:.1} m from a corner (hiding inside {CORNER_REACH}), walking {walking}, placing {}",
                                self.x, self.y, corner, self.placing.is_some()
                            );
                            if hidden && !moving {
                                s.looking = Some(LOOK_SECONDS);
                                out.push(HouseEvent::LookingAround);
                            } else {
                                s.done = true;
                                self.clean = false;
                                self.steps_gap = ORDER_GAP;
                                out.push(HouseEvent::Caught { kid: false });
                            }
                        }
                    }
                    Some(left) => {
                        *left -= dt;
                        if moving && *left < STEPS_SECONDS - grace {
                            s.done = true;
                            s.left = None;
                            self.clean = false;
                            self.steps_gap = ORDER_GAP;
                            out.push(HouseEvent::Caught { kid: s.kid });
                        } else if *left <= 0.0 {
                            s.done = true;
                            s.left = None;
                            self.steps_gap = ORDER_GAP;
                            out.push(HouseEvent::StepsGone);
                        }
                    }
                }
            }
        }
        out
    }

    /// The action button: a treat for a growling dog, start setting the
    /// presents down, eat the cookies, or climb out.
    pub fn act(&mut self) -> HouseEvent {
        if let Some(d) = &mut self.dog {
            if d.growl_left.is_some() {
                d.settled = true;
                d.growl_left = None;
                self.dog_gap = ORDER_GAP;
                return HouseEvent::DogFed;
            }
        }
        let to_tree = self.distance(self.tree);
        if !self.placed && to_tree < REACH {
            self.placing = Some(0.0);
            return HouseEvent::PlacingStart;
        }
        if let Some(c) = self.cookies {
            if self.distance(c) < REACH {
                self.cookies = None;
                return HouseEvent::Ate;
            }
        }
        if self.distance(FIREPLACE) < FIREPLACE_REACH {
            return if self.placed {
                HouseEvent::Leave
            } else {
                HouseEvent::StillHavePresent
            };
        }
        if !self.placed && to_tree < REACH + ALMOST_REACH {
            let (steps, clock) = self.steps_and_clock(self.tree);
            return HouseEvent::Almost { steps, clock };
        }
        HouseEvent::NothingHere
    }

    /// At the tree with something still to set down, and not at it yet.
    pub fn can_place(&self) -> bool {
        !self.placed && self.placing.is_none() && self.distance(self.tree) < REACH
    }

    /// Footsteps to `p` and the hour on the clock face it's at, 1 to 12,
    /// 12 straight ahead. What Tab says, as numbers.
    pub fn steps_and_clock(&self, p: (f64, f64)) -> (u32, u32) {
        (steps_for(self.distance(p)), Self::clock(self.bearing(p)))
    }

    fn clock(bearing: f64) -> u32 {
        match ((bearing.rem_euclid(360.0) / 30.0).round() as u32) % 12 {
            0 => 12,
            h => h,
        }
    }

    /// "right here" when it's in reach, otherwise "4 steps at 2 o'clock".
    fn where_is(&self, p: (f64, f64), reach: f64) -> String {
        if self.distance(p) < reach {
            "right here".into()
        } else {
            let (steps, clock) = self.steps_and_clock(p);
            format!("{} {}", count_steps(steps), words::oclock(clock as f64 * 30.0))
        }
    }

    /// The cat counts steps to its edge, not its middle: "3 steps" means
    /// you can take three and still not tread on it.
    fn where_cat(&self, c: (f64, f64)) -> String {
        let edge = (self.distance(c) - CAT_RADIUS).max(0.0);
        let steps = (edge / STRIDE).floor() as u32;
        let way = words::oclock(Self::clock(self.bearing(c)) as f64 * 30.0);
        if steps == 0 {
            format!("less than a step {way}")
        } else {
            format!("{} {way}", count_steps(steps))
        }
    }

    /// Hold the dog and the stairs off for at least this long: practice
    /// reads its lesson first.
    pub fn hold_off(&mut self, seconds: f64) {
        if let Some(d) = &mut self.dog {
            d.wake_in = d.wake_in.max(seconds);
        }
        if let Some(s) = &mut self.steps {
            s.start_in = s.start_in.max(seconds);
        }
        if self.cat_mind.goal.is_none() {
            self.cat_mind.rest = self.cat_mind.rest.max(seconds);
        }
    }

    /// Practice: the dog gets another go after it barked.
    pub fn retry_dog(&mut self, after: f64) {
        if let Some(d) = &mut self.dog {
            d.settled = false;
            d.growl_left = None;
            d.wake_in = after;
        }
        self.dog_gap = 0.0;
    }

    /// Practice: it's a grown-up on the stairs, not the kid.
    pub fn grown_up(&mut self) {
        if let Some(s) = &mut self.steps {
            s.kid = false;
        }
    }

    /// Practice: it's the kid, and early, so nobody's done before they call.
    pub fn kid_wakes(&mut self) {
        if let Some(s) = &mut self.steps {
            s.kid = true;
            s.start_in = 3.0;
        }
    }

    /// Practice: the stairs creak again after you got caught.
    pub fn retry_steps(&mut self, after: f64) {
        if let Some(s) = &mut self.steps {
            s.done = false;
            s.left = None;
            s.looking = None;
            s.start_in = after;
        }
        self.steps_gap = 0.0;
    }

    /// Where things are, for the status button.
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if self.looking() {
            return "Don't move. They're looking around.".into();
        }
        if self.coming().is_some() {
            parts.push(if self.in_corner() {
                "Someone's coming. You're hiding in a corner.".to_string()
            } else {
                "Someone's coming! Get out, or get in a corner.".to_string()
            });
        }
        if self.placed {
            parts.push(if self.presents > 1 {
                "All the presents are down. Back to the fireplace.".to_string()
            } else {
                "The present is down. Back to the fireplace.".to_string()
            });
        } else {
            parts.push(format!("Tree: {}.", self.where_is(self.tree, REACH)));
        }
        if let Some(c) = self.cookies {
            parts.push(format!("Cookies: {}.", self.where_is(c, REACH)));
        }
        if let Some(c) = self.cat {
            parts.push(format!("Cat: {}.", self.where_cat(c)));
        }
        if let Some(d) = &self.dog {
            if !d.settled {
                parts.push(format!("Dog: {}.", self.where_is((d.x, d.y), REACH)));
            }
        }
        parts.push(format!("Fireplace: {}.", self.where_is(FIREPLACE, FIREPLACE_REACH)));
        parts.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_presents_take_three_holds_worth_and_letting_go_stops() {
        let mut r = empty_room();
        r.presents = 3;
        r.left = 3;
        r.x = r.tree.0;
        r.y = r.tree.1;
        assert_eq!(r.act(), HouseEvent::PlacingStart);
        let mut ev = Vec::new();
        for _ in 0..40 {
            ev.extend(r.step(Walk::default(), true, 1.0 / 30.0, 0.0));
        }
        assert_eq!(r.left, 2);
        ev.extend(r.step(Walk::default(), false, 1.0 / 30.0, 0.0));
        assert!(ev.contains(&HouseEvent::PlacingStopped));
        assert!(!r.placed);
    }

    #[test]
    fn rustling_presents_during_footsteps_gets_you_caught() {
        let mut r = empty_room();
        r.x = r.tree.0;
        r.y = r.tree.1;
        r.presents = 3;
        r.left = 3;
        r.steps = Some(Steps { start_in: 0.0, left: None, kid: true, done: false, looking: None, coming: COMING_SECONDS.0 });
        r.act();
        let mut ev = Vec::new();
        for _ in 0..60 {
            ev.extend(r.step(Walk::default(), true, 1.0 / 30.0, 0.0));
        }
        assert!(ev.contains(&HouseEvent::Caught { kid: true }), "{ev:?}");
    }

    fn empty_room() -> Room {
        let mut r = Room::new(&mut Rng::new(3), 0.0);
        r.cat = None;
        r.dog = None;
        r.steps = None;
        r.cookies = None;
        r.tree = (0.0, 5.0);
        r
    }

    fn walk_to(r: &mut Room, target: (f64, f64)) -> Vec<HouseEvent> {
        let mut out = Vec::new();
        for _ in 0..600 {
            let (dx, dy) = (target.0 - r.x, target.1 - r.y);
            let d = dx.hypot(dy);
            if d < 0.3 {
                break;
            }
            out.extend(r.step(Walk { x: dx / d, y: dy / d }, false, 1.0 / 30.0, 0.0));
        }
        out
    }

    #[test]
    fn a_delivery_goes_tree_then_fireplace() {
        let mut r = empty_room();
        assert_eq!(r.act(), HouseEvent::StillHavePresent);
        let tree = r.tree;
        let ev = walk_to(&mut r, tree);
        assert!(ev.contains(&HouseEvent::AtTree) && ev.contains(&HouseEvent::Step));
        assert_eq!(r.act(), HouseEvent::PlacingStart);
        let mut ev = Vec::new();
        for _ in 0..45 {
            ev.extend(r.step(Walk::default(), true, 1.0 / 30.0, 0.0));
        }
        assert!(ev.contains(&HouseEvent::Placed { left: 0 }) && r.placed, "{ev:?}");
        let ev = walk_to(&mut r, FIREPLACE);
        assert!(ev.contains(&HouseEvent::AtFireplace));
        assert_eq!(r.act(), HouseEvent::Leave);
        assert!(r.clean);
    }

    #[test]
    fn the_dog_barks_unless_it_gets_a_treat() {
        for feed in [false, true] {
            let mut r = empty_room();
            r.dog = Some(Dog { x: 4.0, y: 4.0, wake_in: 0.1, growl_left: None, settled: false });
            let mut ev = Vec::new();
            for i in 0..150 {
                if feed && i == 10 {
                    assert_eq!(r.act(), HouseEvent::DogFed);
                }
                ev.extend(r.step(Walk::default(), false, 1.0 / 30.0, 0.0));
            }
            assert!(ev.contains(&HouseEvent::DogGrowl));
            assert_eq!(ev.contains(&HouseEvent::DogBark), !feed);
            assert_eq!(r.clean, feed);
        }
    }

    #[test]
    fn moving_during_footsteps_gets_you_caught() {
        for keep_walking in [false, true] {
            let mut r = empty_room();
            r.steps = Some(Steps { start_in: 0.0, left: None, kid: true, done: false, looking: None, coming: COMING_SECONDS.0 });
            let mut ev = Vec::new();
            for _ in 0..150 {
                let w = if keep_walking { Walk { x: 0.3, y: 0.0 } } else { Walk::default() };
                ev.extend(r.step(w, false, 1.0 / 30.0, 0.0));
            }
            assert_eq!(ev.contains(&HouseEvent::Caught { kid: true }), keep_walking);
            assert_eq!(ev.contains(&HouseEvent::StepsGone), !keep_walking);
        }
    }

    const DT: f64 = 1.0 / 30.0;

    fn run(r: &mut Room, secs: f64, w: Walk, difficulty: f64) -> Vec<HouseEvent> {
        let mut ev = Vec::new();
        for _ in 0..(secs / DT).round() as usize {
            ev.extend(r.step(w, false, DT, difficulty));
        }
        ev
    }

    // 1. The freeze window.

    #[test]
    fn the_freeze_window_shrinks_from_1_1_to_0_7_by_difficulty_10() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(near(steps_grace(0.0), 1.1));
        assert!(near(steps_grace(-2.0), 1.1));
        assert!(near(steps_grace(5.0), 0.9));
        assert!(near(steps_grace(10.0), 0.7));
        assert!(near(steps_grace(15.0), 0.7));
        assert!(steps_grace(1.0) > steps_grace(2.0));
    }

    #[test]
    fn stopping_after_0_8_seconds_is_safe_on_easy_nights_only() {
        for (difficulty, caught) in [(0.0, false), (10.0, true)] {
            let mut r = empty_room();
            r.steps = Some(Steps { start_in: 0.0, left: None, kid: true, done: false, looking: None, coming: COMING_SECONDS.0 });
            let walk = Walk { x: 0.0, y: 1.0 };
            let mut ev = run(&mut r, 0.8, walk, difficulty);
            ev.extend(run(&mut r, 4.0, Walk::default(), difficulty));
            assert_eq!(ev.contains(&HouseEvent::Caught { kid: true }), caught, "{difficulty}: {ev:?}");
            assert_eq!(ev.contains(&HouseEvent::StepsGone), !caught);
        }
    }

    // 2. One order at a time.

    #[test]
    fn the_dog_waits_for_the_footsteps_and_three_seconds_after() {
        let mut r = empty_room();
        r.steps = Some(Steps { start_in: 0.0, left: None, kid: true, done: false, looking: None, coming: COMING_SECONDS.0 });
        r.dog = Some(Dog { x: 4.0, y: 4.0, wake_in: 0.5, growl_left: None, settled: false });
        let ev = run(&mut r, STEPS_SECONDS + 0.2, Walk::default(), 0.0);
        assert!(ev.contains(&HouseEvent::StepsGone), "{ev:?}");
        assert!(!ev.contains(&HouseEvent::DogGrowl), "{ev:?}");
        let ev = run(&mut r, ORDER_GAP - 0.4, Walk::default(), 0.0);
        assert!(!ev.contains(&HouseEvent::DogGrowl), "growled too soon after the stairs");
        let ev = run(&mut r, 0.5, Walk::default(), 0.0);
        assert!(ev.contains(&HouseEvent::DogGrowl), "{ev:?}");
    }

    #[test]
    fn the_dog_waits_after_you_get_caught_too() {
        let mut r = empty_room();
        r.steps = Some(Steps { start_in: 0.0, left: None, kid: true, done: false, looking: None, coming: COMING_SECONDS.0 });
        r.dog = Some(Dog { x: 4.0, y: 4.0, wake_in: 0.5, growl_left: None, settled: false });
        let ev = run(&mut r, 1.5, Walk { x: 1.0, y: 0.0 }, 0.0);
        assert!(ev.contains(&HouseEvent::Caught { kid: true }), "{ev:?}");
        let ev = run(&mut r, ORDER_GAP - 0.6, Walk::default(), 0.0);
        assert!(!ev.contains(&HouseEvent::DogGrowl));
        assert!(run(&mut r, 0.5, Walk::default(), 0.0).contains(&HouseEvent::DogGrowl));
    }

    #[test]
    fn footsteps_wait_for_the_growl_and_three_seconds_after_the_treat() {
        let mut r = empty_room();
        r.dog = Some(Dog { x: 4.0, y: 4.0, wake_in: 0.0, growl_left: None, settled: false });
        r.steps = Some(Steps { start_in: 0.2, left: None, kid: false, done: false, looking: None, coming: COMING_SECONDS.0 });
        let ev = run(&mut r, 1.0, Walk::default(), 0.0);
        assert!(ev.contains(&HouseEvent::DogGrowl));
        assert!(!ev.contains(&HouseEvent::StepsStart { kid: false }), "{ev:?}");
        assert_eq!(r.act(), HouseEvent::DogFed);
        let ev = run(&mut r, ORDER_GAP - 0.2, Walk::default(), 0.0);
        assert!(!ev.contains(&HouseEvent::StepsStart { kid: false }), "stairs too soon after the treat");
        let ev = run(&mut r, 0.3, Walk::default(), 0.0);
        assert!(ev.contains(&HouseEvent::StepsStart { kid: false }), "{ev:?}");
    }

    #[test]
    fn footsteps_wait_after_a_bark_too() {
        let mut r = empty_room();
        r.dog = Some(Dog { x: 4.0, y: 4.0, wake_in: 0.0, growl_left: None, settled: false });
        r.steps = Some(Steps { start_in: 0.2, left: None, kid: false, done: false, looking: None, coming: COMING_SECONDS.0 });
        let ev = run(&mut r, Room::growl_window(0.0) + 0.1, Walk::default(), 0.0);
        assert!(ev.contains(&HouseEvent::DogBark));
        assert!(!run(&mut r, ORDER_GAP - 0.3, Walk::default(), 0.0).contains(&HouseEvent::StepsStart { kid: false }));
        assert!(run(&mut r, 0.4, Walk::default(), 0.0).contains(&HouseEvent::StepsStart { kid: false }));
    }

    #[test]
    fn tossing_a_treat_while_frozen_is_not_moving() {
        // The schedule keeps these apart now, so set both going by hand.
        let mut r = empty_room();
        r.steps = Some(Steps { start_in: 0.0, left: Some(STEPS_SECONDS), kid: true, done: false, looking: None, coming: COMING_SECONDS.0 });
        r.dog = Some(Dog { x: 4.0, y: 4.0, wake_in: 0.0, growl_left: Some(2.0), settled: false });
        let mut ev = run(&mut r, 1.5, Walk::default(), 6.0);
        assert_eq!(r.act(), HouseEvent::DogFed);
        ev.extend(run(&mut r, STEPS_SECONDS, Walk::default(), 6.0));
        assert!(!ev.iter().any(|e| matches!(e, HouseEvent::Caught { .. })), "{ev:?}");
        assert!(ev.contains(&HouseEvent::StepsGone));
        assert!(r.clean);
    }

    // 3. The cat.

    #[test]
    fn the_cat_sits_well_off_the_walk_to_the_tree() {
        for seed in 0..500 {
            let mut rng = Rng::new(seed);
            let plan = Plan { presents: 1, dog: true, cat: true, steps: true, cookies: seed % 2 == 0 };
            let r = Room::with_plan(&mut rng, plan);
            let c = r.cat.unwrap();
            assert!(to_segment(c, r.tree, FIREPLACE) >= CAT_CLEAR_OF_PATH, "seed {seed}: {c:?} tree {:?}", r.tree);
            assert!(r.distance(c) - CAT_RADIUS > CAT_REARM, "seed {seed}: cat too near the start");
            assert!((c.0 - r.tree.0).hypot(c.1 - r.tree.1) >= CAT_TREE_CLEAR, "seed {seed}: cat by the tree");
            if let Some(k) = r.cookies {
                assert!((c.0 - k.0).hypot(c.1 - k.1) > REACH + CAT_RADIUS, "seed {seed}: cat on the plate");
            }
            assert!(c.0.abs() < HALF_WIDTH - 0.3 && c.1 > 0.3 && c.1 < DEPTH - 0.3, "seed {seed}: {c:?}");
        }
    }

    #[test]
    fn the_cat_counts_steps_to_its_edge() {
        let mut r = empty_room();
        r.x = 0.0;
        r.y = 1.0;
        // Middle 3.0 m ahead, edge 2.3 m: three whole steps, not four or five.
        still_cat(&mut r, (0.0, 4.0));
        assert!(r.describe().contains("Cat: 3 steps straight ahead."), "{}", r.describe());
        // Three steps really are safe.
        let ev = run(&mut r, 3.0 * STRIDE / WALK, Walk { x: 0.0, y: 1.0 }, 0.0);
        assert!(!ev.contains(&HouseEvent::CatYowl) && r.cat.is_some(), "{ev:?}");
        // One footstep counts as one, and closer than that says so.
        r.y = 4.0 - CAT_RADIUS - 0.9;
        assert!(r.describe().contains("Cat: 1 step straight ahead."), "{}", r.describe());
        r.y = 4.0 - CAT_RADIUS - 0.3;
        assert!(r.describe().contains("Cat: less than a step straight ahead."), "{}", r.describe());
    }

    #[test]
    fn the_cat_warns_once_per_approach() {
        let mut r = empty_room();
        r.x = 0.0;
        r.y = 1.0;
        still_cat(&mut r, (3.0, 1.0));
        let cat_x = 3.0;
        let close = |ev: &[HouseEvent]| ev.iter().filter(|e| **e == HouseEvent::CatClose).count();
        // Walk up to just short of the warning, then wobble across its edge.
        let mut ev = Vec::new();
        r.x = cat_x - CAT_RADIUS - CAT_WARN - 0.1;
        ev.extend(r.step(Walk::default(), false, DT, 0.0));
        assert_eq!(close(&ev), 0);
        for _ in 0..6 {
            ev.extend(run(&mut r, 0.2, Walk { x: 1.0, y: 0.0 }, 0.0));
            ev.extend(run(&mut r, 0.2, Walk { x: -1.0, y: 0.0 }, 0.0));
        }
        assert_eq!(close(&ev), 1, "{ev:?}");
        // Backing off to just inside the rearm distance isn't enough to warn again...
        r.x = cat_x - CAT_RADIUS - (CAT_REARM - 0.2);
        ev.extend(run(&mut r, 0.1, Walk::default(), 0.0));
        r.x = cat_x - CAT_RADIUS - 1.0;
        ev.extend(run(&mut r, 0.1, Walk::default(), 0.0));
        assert_eq!(close(&ev), 1);
        // ...past it, it is.
        r.x = cat_x - CAT_RADIUS - (CAT_REARM + 0.1);
        ev.extend(run(&mut r, 0.1, Walk::default(), 0.0));
        r.x = cat_x - CAT_RADIUS - 1.0;
        ev.extend(run(&mut r, 0.1, Walk::default(), 0.0));
        assert_eq!(close(&ev), 2);
        assert!(!ev.contains(&HouseEvent::CatYowl));
    }

    fn grown_up_room() -> Room {
        let mut r = Room::with_plan(&mut Rng::new(4), Plan { presents: 1, dog: false, cat: false, steps: false, cookies: false });
        r.steps = Some(Steps { start_in: 0.0, left: None, kid: false, done: false, looking: None, coming: COMING_SECONDS.0 });
        r
    }

    #[test]
    fn no_house_gets_more_than_two_hazards() {
        let mut rng = Rng::new(1);
        for _ in 0..2000 {
            let p = Plan::random(&mut rng, 20.0);
            assert!([p.dog, p.cat, p.steps].iter().filter(|h| **h).count() <= 2);
        }
    }

    #[test]
    fn a_grown_up_on_the_stairs_catches_you_out_in_the_open() {
        let mut r = grown_up_room();
        // Walking about while they're on the way down is fine...
        let ev = run(&mut r, 3.0, Walk { x: 0.0, y: 0.5 }, 0.0);
        assert!(ev.contains(&HouseEvent::StepsStart { kid: false }) && !ev.iter().any(|e| matches!(e, HouseEvent::Caught { .. })), "{ev:?}");
        // ...but standing in the middle when they get here isn't.
        let ev = run(&mut r, COMING_SECONDS.0, Walk::default(), 0.0);
        assert!(ev.contains(&HouseEvent::Caught { kid: false }), "{ev:?}");
    }

    #[test]
    fn hiding_in_a_corner_and_keeping_still_gets_you_past_them() {
        let mut r = grown_up_room();
        // Walk till you're in a corner: diagonally forward and right.
        let mut ev = Vec::new();
        for _ in 0..(8.0 / DT) as usize {
            let walk = if r.in_corner() { Walk::default() } else { Walk { x: 0.7, y: 0.7 } };
            ev.extend(r.step(walk, false, DT, 0.0));
        }
        assert!(ev.contains(&HouseEvent::InCorner), "{ev:?}");
        ev.extend(run(&mut r, COMING_SECONDS.0 + LOOK_SECONDS + 1.0, Walk::default(), 0.0));
        assert!(ev.contains(&HouseEvent::LookingAround) && ev.contains(&HouseEvent::StepsGone), "{ev:?}");
        assert!(!ev.iter().any(|e| matches!(e, HouseEvent::Caught { .. })));
    }

    #[test]
    fn moving_while_they_look_around_gets_you_caught() {
        let mut r = grown_up_room();
        for _ in 0..(8.0 / DT) as usize {
            let walk = if r.in_corner() { Walk::default() } else { Walk { x: -0.7, y: 0.7 } };
            r.step(walk, false, DT, 0.0);
        }
        let mut ev = Vec::new();
        for _ in 0..(COMING_SECONDS.0 / DT) as usize {
            if r.looking() {
                break;
            }
            ev.extend(r.step(Walk::default(), false, DT, 0.0));
        }
        assert!(r.looking(), "{ev:?}");
        ev.extend(run(&mut r, 0.5, Walk { x: 1.0, y: 0.0 }, 0.0));
        assert!(ev.contains(&HouseEvent::Caught { kid: false }), "{ev:?}");
    }

    /// A cat that naps the whole test.
    fn still_cat(r: &mut Room, p: (f64, f64)) {
        r.cat = Some(p);
        r.cat_mind.goal = None;
        r.cat_mind.rest = f64::INFINITY;
    }

    /// A room with a cat that only wanders.
    fn cat_room(seed: u64, cookies: bool) -> Room {
        let mut r = stalking_cat_room(seed, cookies);
        r.cat_mind.stalks = false;
        r
    }

    fn stalking_cat_room(seed: u64, cookies: bool) -> Room {
        let plan = Plan { presents: 1, dog: false, cat: true, steps: false, cookies };
        Room::with_plan(&mut Rng::new(seed), plan)
    }

    #[test]
    fn a_stalking_cat_swats_you_if_you_stand_still_and_you_can_walk_away_from_it() {
        let mut swatted = 0;
        let mut escaped = 0;
        for seed in 0..40 {
            // Stand still: sooner or later it comes and swats, then bolts.
            let mut r = stalking_cat_room(seed, false);
            let mut ev = Vec::new();
            for _ in 0..(60.0 / DT) as usize {
                ev.extend(r.step(Walk::default(), false, DT, 5.0));
            }
            if ev.contains(&HouseEvent::CatSwat) {
                swatted += 1;
                assert!(cat_gap(&r) > 0.0 && !ev.contains(&HouseEvent::CatYowl), "seed {seed}");
            }
            // Walk away from it whenever it comes: it never catches you.
            let mut r = stalking_cat_room(seed, false);
            let mut ev = Vec::new();
            for _ in 0..(60.0 / DT) as usize {
                let walk = match r.cat_pos() {
                    Some(c) if r.cat_mind.stalk > 0.0 => {
                        // Lap the room with the cat behind you.
                        let (cx, cy) = (0.0, DEPTH / 2.0);
                        let ang = (r.y - cy).atan2(r.x - cx);
                        let (tx, ty) = (-(ang.sin()), ang.cos());
                        let behind = (c.0 - r.x) * tx + (c.1 - r.y) * ty < 0.0;
                        let dir = if behind { 1.0 } else { -1.0 };
                        let next = ang + dir * 0.5;
                        let (gx, gy) = (cx + 3.0 * next.cos(), cy + 3.0 * next.sin());
                        let (wx, wy) = (gx - r.x, gy - r.y);
                        let l = wx.hypot(wy).max(1e-6);
                        let (wx, wy) = (wx / l, wy / l);
                        Walk { x: wx, y: wy }
                    }
                    _ => Walk::default(),
                };
                ev.extend(r.step(walk, false, DT, 5.0));
            }
            if ev.contains(&HouseEvent::CatStalks) && !ev.contains(&HouseEvent::CatSwat) {
                escaped += 1;
            }
        }
        assert!(swatted >= 20, "{swatted}");
        assert!(escaped >= 20, "{escaped}");
    }

    fn cat_gap(r: &Room) -> f64 {
        r.distance(r.cat_pos().unwrap()) - CAT_RADIUS
    }

    #[test]
    fn the_cat_gets_up_and_pads_somewhere_new() {
        for seed in 0..30 {
            let mut r = cat_room(seed, seed % 2 == 0);
            let start = r.cat_pos().unwrap();
            let mut ev = Vec::new();
            let mut walked = false;
            for _ in 0..(30.0 / DT) as usize {
                let before = r.cat_pos().unwrap();
                ev.extend(r.step(Walk::default(), false, DT, 5.0));
                let after = r.cat_pos().unwrap();
                let pace = (after.0 - before.0).hypot(after.1 - before.1);
                // It pads, it doesn't teleport.
                assert!(pace <= CAT_SPEED.1 * DT + 1e-9, "seed {seed}: {pace}");
                walked |= pace > 0.0;
            }
            assert!(ev.contains(&HouseEvent::CatMoves), "seed {seed}: never got up");
            assert!(walked, "seed {seed}");
            let end = r.cat_pos().unwrap();
            assert!(start != end, "seed {seed}");
        }
    }

    #[test]
    fn the_cat_naps_on_the_easy_night_longer_than_on_a_hard_one() {
        let mut gets_up = [0usize; 2];
        for (i, difficulty) in [0.0, 10.0].into_iter().enumerate() {
            for seed in 0..20 {
                let mut r = cat_room(seed, false);
                let ev = run(&mut r, 60.0, Walk::default(), difficulty);
                gets_up[i] += ev.iter().filter(|e| **e == HouseEvent::CatMoves).count();
            }
        }
        assert!(gets_up[0] < gets_up[1], "{gets_up:?}");
    }

    #[test]
    fn the_cat_never_walks_into_a_player_standing_still() {
        let mut came_close = 0;
        for seed in 0..300 {
            let mut r = cat_room(seed, seed % 2 == 0);
            let mut rng = Rng::new(seed + 1000);
            r.x = rng.range(-HALF_WIDTH + 0.3, HALF_WIDTH - 0.3);
            r.y = rng.range(0.3, DEPTH - 0.3);
            if cat_gap(&r) < CAT_KEEP_CLEAR {
                continue;
            }
            r.cat_mind.rest = 0.5;
            let mut closest = f64::MAX;
            for _ in 0..(40.0 / DT) as usize {
                let ev = r.step(Walk::default(), false, DT, 10.0);
                assert!(!ev.contains(&HouseEvent::CatYowl), "seed {seed}");
                let gap = cat_gap(&r);
                assert!(gap >= CAT_KEEP_CLEAR - 1e-9, "seed {seed}: the cat came within {gap}");
                closest = closest.min(gap);
            }
            if closest < 1.0 {
                came_close += 1;
            }
        }
        // It does come and sit by your feet, just not on them.
        assert!(came_close > 30, "{came_close}");
    }

    #[test]
    fn the_cat_never_settles_by_the_tree_the_fireplace_or_the_plate() {
        for seed in 0..200 {
            let mut r = cat_room(seed, seed % 2 == 0);
            let mut rng = Rng::new(seed + 7000);
            r.cat_mind.rest = 0.5;
            let mut waypoint = (0.0, 4.0);
            for i in 0..(60.0 / DT) as usize {
                // Wander about, now and then standing still.
                if i % 90 == 0 {
                    waypoint = (rng.range(-4.5, 4.5), rng.range(0.5, 7.5));
                }
                let (dx, dy) = (waypoint.0 - r.x, waypoint.1 - r.y);
                let d = dx.hypot(dy);
                let w = if d < 0.3 || (i / 45) % 4 == 3 { Walk::default() } else { Walk { x: dx / d, y: dy / d } };
                r.step(w, false, DT, 10.0);
                if i == 900 {
                    r.placed = true;
                    r.left = 0;
                }
                let Some(c) = r.cat_pos() else { break };
                assert!(c.0.abs() <= HALF_WIDTH - CAT_WALL + 1e-9, "seed {seed}: {c:?}");
                assert!(c.1 >= CAT_WALL - 1e-9 && c.1 <= DEPTH - CAT_WALL + 1e-9, "seed {seed}: {c:?}");
                if r.cat_walking() {
                    continue;
                }
                let tree = (c.0 - r.tree.0).hypot(c.1 - r.tree.1);
                assert!(tree >= CAT_TREE_CLEAR - 1e-9, "seed {seed}: napping {tree} m from the tree");
                assert!(c.0.hypot(c.1) >= CAT_FIRE_CLEAR - 1e-9, "seed {seed}: napping by the fireplace");
                if let Some(k) = r.cookies {
                    assert!((c.0 - k.0).hypot(c.1 - k.1) >= CAT_PLATE_CLEAR - 1e-9, "seed {seed}: on the plate");
                }
            }
        }
    }

    #[test]
    fn the_cat_gets_underfoot_on_the_way_to_the_tree() {
        let (mut moves, mut underfoot) = (0, 0);
        for seed in 0..60 {
            let mut r = cat_room(seed, false);
            r.cat_mind.rest = 0.3;
            let tree = r.tree;
            for _ in 0..(20.0 / DT) as usize {
                let me = (r.x, r.y);
                let (dx, dy) = (tree.0 - r.x, tree.1 - r.y);
                let d = dx.hypot(dy);
                if d < REACH || r.cat.is_none() {
                    break;
                }
                // A slow, careful walk straight for the tree.
                let ev = r.step(Walk { x: 0.3 * dx / d, y: 0.3 * dy / d }, false, DT, 10.0);
                if ev.contains(&HouseEvent::CatMoves) {
                    moves += 1;
                    let g = r.cat_mind.goal.unwrap();
                    let ahead = (g.0 - me.0) * dx / d + (g.1 - me.1) * dy / d;
                    if to_segment(g, me, tree) <= CAT_ASIDE + 1e-9 && ahead >= CAT_AHEAD.0 - CAT_ASIDE {
                        underfoot += 1;
                    }
                }
            }
        }
        assert!(underfoot >= 10 && underfoot < moves, "{underfoot} of {moves}");
    }

    #[test]
    fn walking_into_the_cat_steps_on_it() {
        // Napping, straight ahead.
        let mut r = empty_room();
        r.x = 0.0;
        r.y = 1.0;
        still_cat(&mut r, (0.0, 4.0));
        let ev = run(&mut r, 2.0, Walk { x: 0.0, y: 1.0 }, 0.0);
        let warned = ev.iter().position(|e| *e == HouseEvent::CatClose);
        let yowl = ev.iter().position(|e| *e == HouseEvent::CatYowl);
        assert!(warned.is_some() && yowl > warned, "{ev:?}");
        assert!(r.cat.is_none() && !r.clean);

        // Up and walking across in front of you, and you go right for it.
        let mut r = empty_room();
        r.x = 0.0;
        r.y = 1.0;
        r.cat = Some((-2.0, 3.5));
        r.cat_mind.goal = Some((2.0, 3.5));
        r.cat_mind.rest = 0.0;
        let mut ev = Vec::new();
        for _ in 0..(4.0 / DT) as usize {
            let Some(c) = r.cat_pos() else { break };
            let (dx, dy) = (c.0 - r.x, c.1 - r.y);
            let d = dx.hypot(dy);
            ev.extend(r.step(Walk { x: dx / d, y: dy / d }, false, DT, 10.0));
        }
        let warned = ev.iter().position(|e| *e == HouseEvent::CatClose);
        let yowl = ev.iter().position(|e| *e == HouseEvent::CatYowl);
        assert!(warned.is_some() && yowl > warned, "{ev:?}");
        assert!(!r.clean);
    }

    #[test]
    fn tab_follows_the_cat_as_it_walks() {
        let mut r = empty_room();
        r.x = 0.0;
        r.y = 1.0;
        r.cat = Some((-3.0, 4.0));
        r.cat_mind.goal = Some((3.0, 4.0));
        r.cat_mind.rest = 0.0;
        let before = r.describe();
        run(&mut r, 4.0, Walk::default(), 0.0);
        let c = r.cat_pos().unwrap();
        assert!(c.0 > -1.0, "{c:?}");
        let after = r.describe();
        assert_ne!(before, after);
        assert!(after.contains(&format!("Cat: {}.", r.where_cat(c))), "{after}");
    }

    #[test]
    fn the_cat_naps_through_the_practice_lesson() {
        let mut r = cat_room(4, true);
        r.hold_off(30.0);
        let ev = run(&mut r, 29.0, Walk::default(), 0.0);
        assert!(!ev.contains(&HouseEvent::CatMoves));
    }

    // 4. "Right here" means you can reach it.

    #[test]
    fn right_here_means_in_reach() {
        let mut r = empty_room();
        r.cookies = Some((-3.0, 3.0));
        for d in [0.5, REACH - 0.01, REACH + 0.01, 1.4] {
            r.x = r.tree.0;
            r.y = r.tree.1 - d;
            let here = r.describe().contains("Tree: right here.");
            assert_eq!(here, d < REACH, "tree at {d}: {}", r.describe());
            r.x = -3.0;
            r.y = 3.0 - d;
            assert_eq!(r.describe().contains("Cookies: right here."), d < REACH, "{}", r.describe());
        }
        for d in [REACH + 0.1, FIREPLACE_REACH - 0.01, FIREPLACE_REACH + 0.01] {
            r.x = 0.0;
            r.y = d;
            let here = r.describe().contains("Fireplace: right here.");
            assert_eq!(here, d < FIREPLACE_REACH, "fireplace at {d}: {}", r.describe());
            assert_eq!(r.act() == HouseEvent::StillHavePresent, here);
        }
    }

    #[test]
    fn pressing_near_the_tree_says_how_far() {
        let mut r = empty_room();
        // Tree at (0, 5). 2.4 m short and a little to the left of it.
        r.x = -0.8;
        r.y = 5.0 - 2.4;
        let e = r.act();
        let HouseEvent::Almost { steps, clock } = e else { panic!("{e:?}") };
        let said = r.describe();
        let want = format!("Tree: {} {}.", count_steps(steps), words::oclock(clock as f64 * 30.0));
        assert!(said.contains(&want), "{e:?} vs {said}");
        assert_eq!((steps, clock), (4, 1));
        // Right at the edge of reach still counts as in reach, so no Almost.
        r.x = 0.0;
        r.y = 5.0 - REACH + 0.01;
        assert_eq!(r.act(), HouseEvent::PlacingStart);
        r.placing = None;
        // Further than 2 m past reach: nothing.
        r.y = 5.0 - REACH - ALMOST_REACH - 0.1;
        assert_eq!(r.act(), HouseEvent::NothingHere);
        // Presents all down: the tree isn't the point any more.
        r.y = 5.0 - 2.0;
        r.placed = true;
        r.left = 0;
        assert_eq!(r.act(), HouseEvent::NothingHere);
    }

    // 5. Said once per visit.

    #[test]
    fn wobbling_at_the_edge_of_reach_says_at_the_tree_once() {
        let mut r = empty_room();
        r.cookies = Some((-3.0, 3.0));
        let count = |ev: &[HouseEvent], e: &HouseEvent| ev.iter().filter(|x| *x == e).count();
        for (spot, reach, event) in [
            (r.tree, REACH, HouseEvent::AtTree),
            ((-3.0, 3.0), REACH, HouseEvent::AtCookies),
        ] {
            let mut ev = Vec::new();
            r.x = spot.0;
            r.y = spot.1 - reach - 0.2;
            for _ in 0..10 {
                ev.extend(run(&mut r, 0.2, Walk { x: 0.0, y: 1.0 }, 0.0));
                ev.extend(run(&mut r, 0.2, Walk { x: 0.0, y: -1.0 }, 0.0));
            }
            assert_eq!(count(&ev, &event), 1, "{ev:?}");
            // A step or so back isn't leaving.
            r.y = spot.1 - reach - REARM_BEYOND_REACH + 0.1;
            ev.extend(run(&mut r, 0.1, Walk::default(), 0.0));
            r.y = spot.1;
            ev.extend(run(&mut r, 0.1, Walk::default(), 0.0));
            assert_eq!(count(&ev, &event), 1);
            // Walking well away and back is a new visit.
            r.y = spot.1 - reach - REARM_BEYOND_REACH - 0.1;
            ev.extend(run(&mut r, 0.1, Walk::default(), 0.0));
            r.y = spot.1;
            ev.extend(run(&mut r, 0.1, Walk::default(), 0.0));
            assert_eq!(count(&ev, &event), 2, "{ev:?}");
        }
        // The fireplace, once the presents are down.
        r.placed = true;
        r.left = 0;
        let mut ev = Vec::new();
        r.x = 0.0;
        r.y = FIREPLACE_REACH + 0.2;
        for _ in 0..10 {
            ev.extend(run(&mut r, 0.2, Walk { x: 0.0, y: -1.0 }, 0.0));
            ev.extend(run(&mut r, 0.2, Walk { x: 0.0, y: 1.0 }, 0.0));
        }
        assert_eq!(count(&ev, &HouseEvent::AtFireplace), 1, "{ev:?}");
    }

    // 6. After the last present.

    #[test]
    fn tab_after_the_last_present_says_head_home() {
        let mut r = empty_room();
        assert!(r.describe().starts_with("Tree: "));
        r.placed = true;
        r.left = 0;
        assert!(r.describe().starts_with("The present is down. Back to the fireplace. Fireplace: "), "{}", r.describe());
        r.presents = 3;
        assert!(r.describe().starts_with("All the presents are down. Back to the fireplace."), "{}", r.describe());
        assert!(!r.describe().contains("Tree:"));
    }
}

