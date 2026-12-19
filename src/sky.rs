//! The sky: the sleigh, the house you're heading for, and what's in the
//! way. Plain logic, no sound; the play screen turns events into sound.
//!
//! Meters. x is east, y is north, z is up. Headings are degrees clockwise
//! from north, the way Hearken's listener faces.

use crate::rng::Rng;

/// Forward speed with nothing held, boosting, and braking.
pub const CRUISE: f64 = 16.0;
pub const BOOST: f64 = 28.0;
pub const SLOW: f64 = 7.0;
/// How quickly speed changes, meters a second each second.
pub const ACCEL: f64 = 10.0;
/// Degrees a second at full stick.
pub const TURN_RATE: f64 = 80.0;
/// How fast a turn builds up to full rate (degrees a second, per second):
/// a tap nudges, a hold swings.
pub const TURN_ACCEL: f64 = 220.0;
/// Meters a second up or down at full stick.
pub const CLIMB_RATE: f64 = 10.0;
pub const CEILING: f64 = 120.0;
/// The treetops: fly into them and you lose a heart.
pub const TREETOPS: f64 = 3.0;
/// Seconds between one plane or flock showing up and the next.
const TRAFFIC_SPACING: f64 = 1.5;
/// Below this, out over the town, you hear the branches.
pub const LOW_WARNING: f64 = 12.0;
/// How far from the chimney counts as over the roof.
pub const ROOF_RADIUS: f64 = 8.0;
/// How high above the roof you can be and still touch down.
pub const LAND_WINDOW: f64 = 4.0;
/// Faster than this and you bounce off the roof.
pub const LAND_SPEED: f64 = 10.5;
/// This slow or slower is a soft landing.
pub const SOFT_SPEED: f64 = 8.5;
/// Come this near the chimney, then get this far away again, and you missed.
pub const MISS_NEAR: f64 = 15.0;
pub const MISS_AWAY: f64 = 30.0;
/// The yard: close enough to be lining up a landing.
pub const YARD: f64 = 60.0;
/// In the yard the reindeer slow to this unless you boost: just under the
/// landing speed, and slow enough to turn inside the roof.
pub const YARD_SPEED: f64 = 10.0;
/// Near the house and close above the roof, the dive eases to this, so
/// holding Down till the chime doesn't carry you through the roof.
pub const FLARE_RATE: f64 = 3.0;
/// How far out the flare and the altitude pings begin.
pub const APPROACH: f64 = 110.0;
/// Seconds after a hit when nothing else can hit you.
pub const SAFE_SECONDS: f64 = 2.5;
/// How close counts as flying through a star: across, and up or down.
pub const STAR_REACH: f64 = 9.0;
pub const STAR_HEIGHT: f64 = 6.0;
/// How long a star hangs there before it fades.
pub const STAR_LIFE: f64 = 30.0;
/// Angry geese turn around after they miss you and chase you this fast:
/// quicker than cruising, slower than a boost.
pub const GEESE_CHASE: f64 = 21.0;
/// Get this far ahead of a chasing flock and they give up.
pub const GEESE_LOSE: f64 = 50.0;
/// A chasing flock waits outside while you deliver, and comes back after
/// you for this many more trips unless you shake it.
pub const GEESE_HOUSES: u32 = 2;
/// How far behind you it starts when you take off again.
const GEESE_BEHIND: f64 = 25.0;
/// Degrees a second a flock turns toward you on its first pass: at the
/// start of the night, and by about house 12.
const GEESE_STEER: (f64, f64) = (26.0, 34.0);
/// Meters a second it drifts up or down toward your height on that pass.
const GEESE_DRIFT: (f64, f64) = (0.2, 0.8);
/// How far ahead a flock shows up, flying at you this fast.
const GEESE_AHEAD: f64 = 120.0;
const GEESE_SPEED: f64 = 8.0;
/// A flock in the face spins you this far round.
const GEESE_SPIN: f64 = 150.0;
/// How fast they follow you up or down: you can climb or dive away.
const GEESE_CHASE_CLIMB: f64 = 2.5;
/// Seconds a flock takes to turn round, or lift off after you, and get up
/// to full chasing speed: your head start.
const GEESE_TURN: f64 = 1.5;

/// A (start of the night, about house 12) pair, for this far into the night.
/// An angle in degrees, wrapped to -180 to 180.
pub fn wrap_degrees(d: f64) -> f64 {
    (d + 540.0).rem_euclid(360.0) - 180.0
}

/// An angle in radians, wrapped to -pi to pi.
pub fn wrap_radians(mut r: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    while r > PI {
        r -= TAU;
    }
    while r < -PI {
        r += TAU;
    }
    r
}

fn night(start_late: (f64, f64), difficulty: f64) -> f64 {
    let k = (difficulty / 12.0).clamp(0.0, 1.0);
    start_late.0 + (start_late.1 - start_late.0) * k
}

/// What a miss was: over the top, or past the side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Miss {
    /// This many meters too high, at your lowest.
    High(f64),
    Wide,
}

/// How much the reindeer still help: 1 early in the night, fading to 0 as
/// it gets busy. They slow you down in the yard, ease your dive near the
/// roof, and the roof's a little roomier.
pub fn assist(difficulty: f64) -> f64 {
    (1.0 - (difficulty - 5.0) / 10.0).clamp(0.0, 1.0)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sleigh {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub heading: f64,
    pub speed: f64,
    /// Degrees a second you're turning right now (eases in).
    pub turning: f64,
}

impl Sleigh {
    pub fn forward(&self) -> (f64, f64) {
        let h = self.heading.to_radians();
        (h.sin(), h.cos())
    }

    pub fn right(&self) -> (f64, f64) {
        let h = self.heading.to_radians();
        (h.cos(), -h.sin())
    }

    pub fn distance_to(&self, x: f64, y: f64) -> f64 {
        (x - self.x).hypot(y - self.y)
    }

    /// Where (x, y) is from where you face, degrees clockwise, -180 to 180.
    pub fn bearing_to(&self, x: f64, y: f64) -> f64 {
        let abs = (x - self.x).atan2(y - self.y).to_degrees();
        wrap_degrees(abs - self.heading)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct House {
    pub x: f64,
    pub y: f64,
    /// The roof's height.
    pub roof: f64,
    pub family: usize,
}

/// A rival company's delivery drone, circling the roof so nobody can land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drone {
    /// Where it is round the chimney, in radians, and which way it's going.
    pub angle: f64,
    pub dir: f64,
    /// Seconds it's been up, for its bobbing.
    pub age: f64,
}

/// How far out from the chimney a drone circles: right across the way in.
pub const DRONE_ORBIT: f64 = 11.0;
/// How fast it goes round, meters a second.
pub const DRONE_SPEED: f64 = 8.0;
/// How high above the roof it flies: right where you come in to land.
pub const DRONE_HEIGHT: f64 = 4.5;
/// Get this close to it and you clip it.
pub const DRONE_REACH: f64 = 4.0;
pub const DRONE_REACH_UP: f64 = 3.0;
/// Rudolph's nose reaches this far, this many degrees either side of dead ahead.
pub const ZAP_RANGE: f64 = 70.0;
pub const ZAP_AIM: f64 = 12.0;
/// Seconds before the nose can flash again.
pub const ZAP_RECHARGE: f64 = 2.0;

/// What a press of the nose did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zap {
    /// Still recharging.
    Recharging,
    /// Flashed at nothing.
    Missed,
    /// Got it: where it was when it went down.
    Downed(f64, f64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Plane,
    Geese,
}

impl Kind {
    /// How close, across and up and down, counts as a hit.
    fn reach(self) -> (f64, f64) {
        match self {
            Kind::Plane => (12.0, 7.0),
            Kind::Geese => (9.0, 5.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hazard {
    pub id: u32,
    pub kind: Kind,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub age: f64,
    closest: f64,
    missed: bool,
    /// These geese turn around once they've missed you.
    angry: bool,
    /// Chasing you: seconds since they turned round (or took off after
    /// you again), just above 0 at the start.
    chase: f64,
    /// Trips left before a chasing flock gives up on its own.
    houses: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SkyEvent {
    Spawned { id: u32, kind: Kind },
    Gone { id: u32 },
    /// Geese that missed you turned around and are coming after you.
    Chasing { id: u32 },
    NearMiss { id: u32 },
    Hit { id: u32, kind: Kind },
    /// Clipped a delivery drone.
    DroneHit,
    /// You outran a chasing flock.
    Shook { id: u32 },
    /// Into the treetops.
    Treetops,
    /// Into the side of the house.
    Crash,
    /// Too fast onto the roof.
    Bounce,
    Gust { from_left: bool },
    EnterYard,
    /// Flew by the chimney and away again without landing.
    Missed(Miss),
    Landed { soft: bool },
    /// A star to fly through, and what became of it.
    StarSpawned,
    StarGot,
    StarGone,
}

/// A twinkling star off your route: fly through it for a bonus.
#[derive(Clone, Debug)]
pub struct Star {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub left: f64,
}

/// The stick and triggers, already read: -1 to 1, right and up positive.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fly {
    pub turn: f64,
    pub climb: f64,
    pub boost: bool,
    pub brake: bool,
}

pub struct Sky {
    /// No hazards on their own: practice.
    pub calm: bool,
    /// Stars turn up on their own (real nights).
    pub stars_on: bool,
    /// Real nights put drones round some roofs; practice sends its own.
    pub drones_on: bool,
    /// The drone round this house's roof, if there is one.
    pub drone: Option<Drone>,
    /// Just clipped the drone: a moment before it can again.
    drone_safe: f64,
    /// A drone has turned up tonight.
    seen_drone: bool,
    /// Seconds till the nose can flash again.
    zap_in: f64,
    /// Chance a flock of geese turns around and chases you.
    pub geese_anger: f64,
    pub star: Option<Star>,
    star_in: f64,
    /// The chance a trip between houses gets a star.
    pub star_chance: f64,
    /// How roomy the roof is right now (shrinks as the night gets busy).
    pub roof_radius: f64,
    pub sleigh: Sleigh,
    pub house: House,
    pub hazards: Vec<Hazard>,
    pub flight_time: f64,
    next_id: u32,
    plane_in: f64,
    /// Seconds till another plane or flock may show up after the last.
    spaced: f64,
    geese_in: f64,
    gust: Option<(f64, f64, f64)>,
    gust_tried: bool,
    safe: f64,
    bounced: bool,
    in_yard: bool,
    /// Misses and bounces at this house.
    pub tries: u32,
    /// The lowest you've been over the roof this time by, once you're close.
    by: Option<f64>,
    /// No traffic till the first delivery: let a new player hear the job first.
    pub first_house: bool,
    /// Families visited lately, so the same name doesn't come round twice a night.
    recent: Vec<usize>,
}

impl Sky {
    /// The start of the night: up over the town, the first house picked.
    pub fn new(rng: &mut Rng) -> Sky {
        let sleigh = Sleigh {
            x: 0.0,
            y: 0.0,
            z: 40.0,
            heading: 0.0,
            speed: CRUISE,
            turning: 0.0,
        };
        let house = pick_house(rng, &sleigh, &[]);
        let first = house.family;
        Sky {
            calm: false,
            stars_on: false,
            drones_on: false,
            drone: None,
            drone_safe: 0.0,
            seen_drone: false,
            zap_in: 0.0,
            geese_anger: 0.5,
            star: None,
            star_in: 35.0,
            star_chance: 0.4,
            roof_radius: ROOF_RADIUS,
            sleigh,
            house,
            hazards: Vec::new(),
            flight_time: 0.0,
            next_id: 1,
            plane_in: 12.0,
            spaced: 0.0,
            geese_in: 22.0,
            first_house: true,
            recent: vec![first],
            gust: None,
            gust_tried: false,
            safe: 0.0,
            bounced: false,
            tries: 0,
            by: None,
            in_yard: false,
        }
    }

    /// Off the roof after a delivery, with the next house picked.
    pub fn take_off(&mut self, rng: &mut Rng, delivered: u32) {
        // Some trips get a star, a couple of seconds out, while the house
        // is still far off. One per trip at most.
        self.star_in = if rng.chance(self.star_chance) { rng.range(1.5, 3.0) } else { f64::MAX };
        // Back up to cruising height, where the planes are.
        self.sleigh.z = self.house.roof + 22.0;
        self.sleigh.speed = CRUISE;
        self.sleigh.heading = rng.range(0.0, 360.0);
        self.house = pick_house(rng, &self.sleigh, &self.recent);
        // From the second house on, more and more roofs have a drone round
        // them, and the third always does if none has yet.
        self.drone = None;
        let chance = if delivered < 1 { 0.0 } else { (0.3 + delivered as f64 * 0.04).min(0.6) };
        if self.drones_on && (rng.chance(chance) || delivered == 2 && !self.seen_drone) {
            self.add_drone(rng);
            self.seen_drone = true;
        }
        self.recent.push(self.house.family);
        if self.recent.len() > 12 {
            self.recent.remove(0);
        }
        self.sleigh.turning = 0.0;
        self.flight_time = 0.0;
        self.gust = None;
        self.gust_tried = false;
        self.bounced = false;
        self.in_yard = false;
        self.tries = 0;
        self.by = None;
        self.safe = SAFE_SECONDS;
        // A chasing flock was circling the house: it comes after you
        // again, a little way behind, one trip fewer to go.
        let (fx, fy) = self.sleigh.forward();
        let (x, y, z) = (self.sleigh.x, self.sleigh.y, self.sleigh.z);
        self.hazards.retain_mut(|h| {
            if h.chase <= 0.0 || h.houses == 0 {
                return false;
            }
            h.houses -= 1;
            h.x = x - fx * GEESE_BEHIND;
            h.y = y - fy * GEESE_BEHIND;
            h.z = z;
            h.age = 0.0;
            h.closest = f64::MAX;
            h.missed = true;
            h.chase = f64::MIN_POSITIVE;
            true
        });
        if self.first_house {
            self.first_house = false;
            self.plane_in = rng.range(8.0, 12.0);
            self.geese_in = rng.range(16.0, 22.0);
        }
        // Every trip gets something in the way, a few seconds out, while
        // the house is still far off. The other kind is lined up a few
        // seconds behind it: early on it waits for the first to clear (and
        // usually the yard beats it), later in the night it comes anyway.
        if rng.chance(0.55) {
            self.plane_in = rng.range(3.0, 6.0);
            self.geese_in = rng.range(6.5, 8.5);
        } else {
            self.geese_in = rng.range(3.0, 6.0);
            self.plane_in = rng.range(6.5, 8.5);
        }
    }

    /// A drone round this house's roof, starting somewhere random.
    pub fn add_drone(&mut self, rng: &mut Rng) {
        self.drone = Some(Drone { angle: rng.range(0.0, std::f64::consts::TAU), dir: rng.sign(), age: 0.0 });
    }

    /// Where the drone is, if there is one.
    pub fn drone_at(&self) -> Option<(f64, f64, f64)> {
        self.drone.map(|d| {
            (
                self.house.x + d.angle.sin() * DRONE_ORBIT,
                self.house.y + d.angle.cos() * DRONE_ORBIT,
                self.house.roof + DRONE_HEIGHT + (d.age * 0.9).sin() * 1.2,
            )
        })
    }

    /// Flash Rudolph's nose straight ahead.
    pub fn zap(&mut self) -> Zap {
        if self.zap_in > 0.0 {
            return Zap::Recharging;
        }
        self.zap_in = ZAP_RECHARGE;
        let Some((x, y, z)) = self.drone_at() else { return Zap::Missed };
        let s = &self.sleigh;
        if s.distance_to(x, y) < ZAP_RANGE && s.bearing_to(x, y).abs() < ZAP_AIM {
            self.drone = None;
            return Zap::Downed(x, y, z);
        }
        Zap::Missed
    }

    /// Move the next house further off along the same line (practice, so a
    /// lesson has room).
    pub fn push_house_out(&mut self, at_least: f64) {
        let d = self.distance_to_house();
        if d < at_least && d > 1.0 {
            let k = at_least / d;
            self.house.x = self.sleigh.x + (self.house.x - self.sleigh.x) * k;
            self.house.y = self.sleigh.y + (self.house.y - self.sleigh.y) * k;
        }
    }

    /// All hazards gone at once, as when the sleigh lands.
    /// Everything but a chasing flock: that waits outside for you.
    pub fn clear_hazards(&mut self) -> Vec<SkyEvent> {
        let mut out = Vec::new();
        self.hazards.retain(|h| {
            if h.chase > 0.0 && h.houses > 0 {
                return true;
            }
            out.push(SkyEvent::Gone { id: h.id });
            false
        });
        out
    }

    /// Flocks still after you, by id.
    pub fn chasers(&self) -> Vec<u32> {
        self.hazards.iter().filter(|h| h.chase > 0.0).map(|h| h.id).collect()
    }

    pub fn distance_to_house(&self) -> f64 {
        self.sleigh.distance_to(self.house.x, self.house.y)
    }

    pub fn above_roof(&self) -> f64 {
        self.sleigh.z - self.house.roof
    }

    /// Low enough over the town to hit the treetops if you keep going down.
    /// Never in the yard, and on the way in to a house only below its roof,
    /// so coming down to land never counts.
    pub fn near_trees(&self) -> bool {
        let d = self.distance_to_house();
        let top = if d < APPROACH { self.house.roof.min(LOW_WARNING) } else { LOW_WARNING };
        d > YARD && self.sleigh.z < top
    }

    pub fn step(&mut self, fly: Fly, dt: f64, difficulty: f64, rng: &mut Rng) -> Vec<SkyEvent> {
        let mut out = Vec::new();
        self.flight_time += dt;
        self.safe = (self.safe - dt).max(0.0);

        // Speed, heading and height.
        let d0 = self.distance_to_house();
        let above0 = self.above_roof();
        let mut want = if fly.brake {
            SLOW
        } else if fly.boost {
            BOOST
        } else {
            CRUISE
        };
        let help = assist(difficulty);
        self.roof_radius = ROOF_RADIUS - 2.0 * (1.0 - help);
        if d0 < YARD && !fly.boost {
            want = want.min(YARD_SPEED + (CRUISE - YARD_SPEED) * (1.0 - help));
        }
        let mut climb = fly.climb.clamp(-1.0, 1.0) * CLIMB_RATE;
        if d0 < APPROACH && above0 < LAND_WINDOW + 6.0 {
            climb = climb.max(-(FLARE_RATE + 3.0 * (1.0 - help)));
        }
        let s = &mut self.sleigh;
        let dv = (want - s.speed).clamp(-ACCEL * dt, ACCEL * dt);
        s.speed += dv;
        let want_turn = fly.turn.clamp(-1.0, 1.0) * TURN_RATE;
        // Letting go stops the turn at once; pressing builds it up.
        if want_turn == 0.0 || want_turn.signum() != s.turning.signum() {
            s.turning = 0.0;
        }
        let step = TURN_ACCEL * dt;
        s.turning = if want_turn.abs() <= s.turning.abs() {
            want_turn
        } else {
            s.turning + (want_turn - s.turning).clamp(-step, step)
        };
        s.heading = (s.heading + s.turning * dt).rem_euclid(360.0);
        s.z = (s.z + climb * dt).min(CEILING);
        let (fx, fy) = s.forward();
        s.x += fx * s.speed * dt;
        s.y += fy * s.speed * dt;
        if let Some((left, gx, gy)) = &mut self.gust {
            s.x += *gx * dt;
            s.y += *gy * dt;
            *left -= dt;
            if *left <= 0.0 {
                self.gust = None;
            }
        }

        // The house.
        let d = self.distance_to_house();
        if d < YARD && !self.in_yard {
            self.in_yard = true;
            out.push(SkyEvent::EnterYard);
            if !self.gust_tried {
                self.gust_tried = true;
                if difficulty >= 2.0 && rng.chance((0.2 + difficulty * 0.04).min(0.6)) {
                    let side = rng.sign();
                    let (rx, ry) = self.sleigh.right();
                    // From the left pushes you right; harder late in the night.
                    let push = 3.5 + 2.0 * (1.0 - assist(difficulty));
                    self.gust = Some((1.6, rx * side * push, ry * side * push));
                    out.push(SkyEvent::Gust { from_left: side > 0.0 });
                }
            }
        } else if d > YARD + 25.0 {
            self.in_yard = false;
        }
        if d < MISS_NEAR {
            let above = self.above_roof();
            self.by = Some(self.by.map_or(above, |low| low.min(above)));
        } else if d > MISS_AWAY {
            if let Some(low) = self.by.take() {
                let over = low - LAND_WINDOW;
                let miss = if over > 0.0 { Miss::High(over) } else { Miss::Wide };
                self.tries += 1;
                out.push(SkyEvent::Missed(miss));
            }
        }
        if d < self.roof_radius {
            let above = self.above_roof();
            if above < 0.0 {
                out.push(SkyEvent::Crash);
                self.by = None;
                self.knock_back();
                return out;
            }
            if above <= LAND_WINDOW && !self.bounced {
                if self.sleigh.speed <= LAND_SPEED {
                    out.push(SkyEvent::Landed {
                        soft: self.sleigh.speed <= SOFT_SPEED,
                    });
                    out.extend(self.clear_hazards());
                    return out;
                }
                self.bounced = true;
                // That was this try: going on past isn't another miss.
                self.tries += 1;
                self.by = None;
                self.sleigh.z = self.house.roof + 8.0;
                out.push(SkyEvent::Bounce);
            }
            // Back up out of the window: free to come down again.
            if self.above_roof() > LAND_WINDOW {
                self.bounced = false;
            }
        } else if d > self.roof_radius + 3.0 {
            self.bounced = false;
        }
        // The drone goes round; fly into it and it knocks you up and back.
        self.drone_safe = (self.drone_safe - dt).max(0.0);
        self.zap_in = (self.zap_in - dt).max(0.0);
        if let Some(d) = &mut self.drone {
            d.angle += d.dir * DRONE_SPEED / DRONE_ORBIT * dt;
            d.age += dt;
        }
        if let Some((x, y, z)) = self.drone_at() {
            let close = self.sleigh.distance_to(x, y) < DRONE_REACH && (self.sleigh.z - z).abs() < DRONE_REACH_UP;
            if self.drone_safe <= 0.0 && close {
                out.push(SkyEvent::DroneHit);
                self.by = None;
                self.knock_back();
                self.drone_safe = 2.0;
            }
        }
        if self.sleigh.z < TREETOPS {
            out.push(SkyEvent::Treetops);
            self.sleigh.z = 20.0;
            self.safe = SAFE_SECONDS;
        }

        self.spawn(dt, difficulty, rng, &mut out);
        self.move_hazards(dt, difficulty, &mut out);
        self.update_star(dt, rng, &mut out);
        out
    }

    /// Put a star out now, off to one side and up or down a bit.
    pub fn send_star(&mut self, rng: &mut Rng) -> Vec<SkyEvent> {
        // On your way: part way to the house and a little off the line,
        // so grabbing it is a small swerve, not a detour.
        let s = &self.sleigh;
        let (hx, hy) = (self.house.x - s.x, self.house.y - s.y);
        let to_house = hx.hypot(hy).max(1.0);
        let ahead = (to_house * 0.55).clamp(70.0, 150.0);
        let off = (rng.sign() * rng.range(20.0, 30.0)).to_radians();
        let (ux, uy) = (hx / to_house, hy / to_house);
        let (dx, dy) = (ux * off.cos() - uy * off.sin(), ux * off.sin() + uy * off.cos());
        let dz = rng.sign() * rng.range(5.0, 12.0);
        self.star = Some(Star {
            x: s.x + dx * ahead,
            y: s.y + dy * ahead,
            z: (s.z + dz).clamp(18.0, 100.0),
            left: STAR_LIFE,
        });
        vec![SkyEvent::StarSpawned]
    }

    fn update_star(&mut self, dt: f64, rng: &mut Rng, out: &mut Vec<SkyEvent>) {
        if let Some(st) = &mut self.star {
            st.left -= dt;
            let s = &self.sleigh;
            if s.distance_to(st.x, st.y) < STAR_REACH && (s.z - st.z).abs() < STAR_HEIGHT {
                self.star = None;
                out.push(SkyEvent::StarGot);
            } else if st.left <= 0.0 {
                self.star = None;
                out.push(SkyEvent::StarGone);
            }
            return;
        }
        if !self.stars_on || self.calm || self.first_house {
            return;
        }
        self.star_in -= dt;
        if self.star_in <= 0.0 && self.distance_to_house() > YARD + 30.0 {
            self.star_in = f64::MAX;
            out.extend(self.send_star(rng));
        }
    }

    /// Thrown back off the house after hitting it.
    fn knock_back(&mut self) {
        let (fx, fy) = self.sleigh.forward();
        self.sleigh.x -= fx * 18.0;
        self.sleigh.y -= fy * 18.0;
        self.sleigh.z = self.house.roof + 10.0;
        self.sleigh.speed = SLOW;
        self.safe = SAFE_SECONDS;
    }

    fn spawn(&mut self, dt: f64, difficulty: f64, rng: &mut Rng, out: &mut Vec<SkyEvent>) {
        if self.calm || self.first_house {
            return;
        }
        // Two at once early on, three later in the night, but never two
        // warnings in the same breath.
        self.spaced = (self.spaced - dt).max(0.0);
        let most = if difficulty >= 8.0 { 3 } else { 2 };
        if self.hazards.len() < most && self.spaced <= 0.0 {
            self.plane_in -= dt;
            self.geese_in -= dt;
        }
        // Nothing new over the yard.
        let near_house = self.distance_to_house() < YARD + 30.0;
        if self.plane_in <= 0.0 {
            self.plane_in = gap(18.0, 4.0, difficulty) * rng.range(0.7, 1.3);
            // Away from the roofs. Down low it comes in level with you.
            if !near_house {
                self.spawn_plane(difficulty, rng, out);
            }
        }
        if self.geese_in <= 0.0 {
            self.geese_in = gap(20.0, 5.0, difficulty) * rng.range(0.7, 1.3);
            if !near_house {
                self.spawn_geese(rng, out);
            }
        }
    }

    /// One hazard now, whatever the timers say: practice sends its own.
    pub fn send(&mut self, kind: Kind, rng: &mut Rng) -> Vec<SkyEvent> {
        let mut out = Vec::new();
        match kind {
            Kind::Plane => self.spawn_plane(0.0, rng, &mut out),
            Kind::Geese => self.spawn_geese(rng, &mut out),
        }
        out
    }

    /// A plane timed to cross your path a few seconds ahead.
    fn spawn_plane(&mut self, difficulty: f64, rng: &mut Rng, out: &mut Vec<SkyEvent>) {
        let s = self.sleigh.clone();
        let (fx, fy) = s.forward();
        let (rx, ry) = s.right();
        let speed = (50.0 + difficulty * 2.0).min(70.0);
        let t = 6.5;
        let (px, py) = (s.x + fx * s.speed * t, s.y + fy * s.speed * t);
        let side = rng.sign();
        let (vx, vy) = (-rx * side * speed, -ry * side * speed);
        // Level ones you have to dodge. High or low ones only hit you if you
        // climb or dive into them, so the warning's height word matters.
        let roll = rng.f();
        // Later in the night more of them come in right at your height.
        let level = (0.4 + difficulty * 0.03).min(0.75);
        let dz = if roll < level || s.z < 25.0 {
            rng.range(-2.0, 2.0)
        } else if roll < (1.0 + level) / 2.0 {
            rng.range(9.0, 12.0)
        } else {
            -rng.range(9.0, 12.0)
        };
        self.add(Kind::Plane, px - vx * t, py - vy * t, s.z + dz, vx, vy, out);
    }

    /// A flock dead ahead, coming at you.
    fn spawn_geese(&mut self, rng: &mut Rng, out: &mut Vec<SkyEvent>) {
        let s = self.sleigh.clone();
        let (fx, fy) = s.forward();
        let (rx, ry) = s.right();
        let off = rng.range(-8.0, 8.0);
        self.add(
            Kind::Geese,
            s.x + fx * GEESE_AHEAD + rx * off,
            s.y + fy * GEESE_AHEAD + ry * off,
            s.z + rng.range(-1.5, 1.5),
            -fx * GEESE_SPEED,
            -fy * GEESE_SPEED,
            out,
        );
        let angry = rng.chance(self.geese_anger);
        if let Some(h) = self.hazards.last_mut() {
            h.angry = angry;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, kind: Kind, x: f64, y: f64, z: f64, vx: f64, vy: f64, out: &mut Vec<SkyEvent>) {
        let id = self.next_id;
        self.next_id += 1;
        self.hazards.push(Hazard {
            id,
            kind,
            x,
            y,
            z,
            vx,
            vy,
            age: 0.0,
            closest: f64::MAX,
            missed: false,
            angry: false,
            chase: 0.0,
            houses: 0,
        });
        out.push(SkyEvent::Spawned { id, kind });
        self.spaced = TRAFFIC_SPACING;
    }

    fn move_hazards(&mut self, dt: f64, difficulty: f64, out: &mut Vec<SkyEvent>) {
        let steer = night(GEESE_STEER, difficulty).to_radians() * dt;
        let drift = night(GEESE_DRIFT, difficulty) * dt;
        let s = self.sleigh.clone();
        let safe = self.safe > 0.0;
        // Over the yard, traffic climbs away: the closer you get, the calmer.
        let calm = self.distance_to_house() < YARD + 10.0;
        let mut spun = None;
        self.hazards.retain_mut(|h| {
            h.age += dt;
            // Away from your height, never up or down through it. A
            // chasing flock follows you right into the yard, though.
            // Geese don't care about yards.
            if calm && h.kind == Kind::Plane && (h.z - s.z).abs() < 15.0 {
                h.z += if h.z < s.z { -8.0 } else { 8.0 } * dt;
            }
            if h.chase > 0.0 {
                let (dx, dy) = (s.x - h.x, s.y - h.y);
                let d = dx.hypot(dy).max(0.1);
                if d > GEESE_LOSE {
                    // Shaken off: they peel away honking.
                    out.push(SkyEvent::Shook { id: h.id });
                    out.push(SkyEvent::Gone { id: h.id });
                    return false;
                }
                h.chase += dt;
                let speed = GEESE_CHASE * (h.chase / GEESE_TURN).min(1.0);
                h.vx = dx / d * speed;
                h.vy = dy / d * speed;
                h.z += (s.z - h.z).clamp(-GEESE_CHASE_CLIMB * dt, GEESE_CHASE_CLIMB * dt);
                h.age = h.age.min(20.0);
            } else if h.kind == Kind::Geese && !h.missed {
                // First pass: they bend toward you, so holding your
                // course gets you a face full of feathers.
                let want = (s.x - h.x).atan2(s.y - h.y);
                let now = h.vx.atan2(h.vy);
                let turn = wrap_radians(want - now);
                let a = now + turn.clamp(-steer, steer);
                let v = h.vx.hypot(h.vy);
                h.vx = a.sin() * v;
                h.vy = a.cos() * v;
                h.z += (s.z - h.z).clamp(-drift, drift);
            }
            h.x += h.vx * dt;
            h.y += h.vy * dt;
            let across = s.distance_to(h.x, h.y);
            let (reach, height) = h.kind.reach();
            // A chasing flock that follows you into the yard circles the
            // house instead: it'll be waiting when you come back out.
            let circling = calm && h.chase > 0.0;
            if !safe && !circling && across < reach && (h.z - s.z).abs() < height {
                if h.kind == Kind::Geese {
                    spun = Some(if h.id % 2 == 0 { GEESE_SPIN } else { -GEESE_SPIN });
                }
                out.push(SkyEvent::Hit { id: h.id, kind: h.kind });
                out.push(SkyEvent::Gone { id: h.id });
                return false;
            }
            if across < h.closest {
                h.closest = across;
            } else if !h.missed && h.closest < 35.0 && across > h.closest + 2.0 {
                h.missed = true;
                out.push(SkyEvent::NearMiss { id: h.id });
                if h.angry {
                    h.angry = false;
                    h.chase = f64::MIN_POSITIVE;
                    h.houses = GEESE_HOUSES;
                    h.closest = f64::MAX;
                    h.missed = false;
                    out.push(SkyEvent::Chasing { id: h.id });
                }
            }
            if h.age > 30.0 || (h.age > 3.0 && across > 450.0) {
                out.push(SkyEvent::Gone { id: h.id });
                return false;
            }
            true
        });
        // Feathers everywhere: spun round, slowed and knocked down a bit.
        if let Some(spin) = spun {
            let sl = &mut self.sleigh;
            sl.heading = (sl.heading + spin).rem_euclid(360.0);
            sl.speed = SLOW;
            sl.z = (sl.z - 4.0).max(TREETOPS + 6.0);
            sl.turning = 0.0;
            self.safe = SAFE_SECONDS;
        }
    }
}

/// Seconds between one kind of traffic: shrinking with the night down to
/// `floor` by house 10 or so, then on down toward half that for anyone
/// still going.
fn gap(start: f64, floor: f64, difficulty: f64) -> f64 {
    let base = (start - difficulty * 1.4).max(floor);
    let late = ((difficulty - 11.0) / 20.0).clamp(0.0, 0.5);
    base * (1.0 - late)
}

/// The next house: a few hundred meters off, somewhere you're roughly
/// facing so the night keeps moving.
fn pick_house(rng: &mut Rng, s: &Sleigh, recent: &[usize]) -> House {
    let n = crate::words::FAMILIES.len();
    let mut family = rng.below(n);
    for _ in 0..n {
        if !recent.contains(&family) {
            break;
        }
        family = (family + 1) % n;
    }
    let d = rng.range(170.0, 300.0);
    let b = (s.heading + rng.range(-110.0, 110.0)).to_radians();
    House {
        x: s.x + b.sin() * d,
        y: s.y + b.cos() * d,
        roof: rng.range(6.0, 10.0),
        family,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sky with one house straight ahead and nothing else.
    fn sky_with_house_ahead(distance: f64) -> (Sky, Rng) {
        let mut rng = Rng::new(7);
        let mut sky = Sky::new(&mut rng);
        sky.house = House {
            x: 0.0,
            y: distance,
            roof: 8.0,
            family: 0,
            };
        sky.plane_in = 1e9;
        sky.geese_in = 1e9;
        sky.first_house = false;
        (sky, rng)
    }

    #[test]
    fn coming_in_slow_and_low_lands_softly() {
        let (mut sky, mut rng) = sky_with_house_ahead(60.0);
        sky.sleigh.z = 10.0;
        sky.sleigh.speed = SLOW;
        let fly = Fly { brake: true, ..Fly::default() };
        let mut landed = None;
        for _ in 0..600 {
            for e in sky.step(fly, 1.0 / 30.0, 0.0, &mut rng) {
                if let SkyEvent::Landed { soft } = e {
                    landed = Some(soft);
                }
            }
            if landed.is_some() {
                break;
            }
        }
        assert_eq!(landed, Some(true));
    }

    #[test]
    fn a_drone_round_the_roof_clips_you_unless_you_zap_it_first() {
        // Parked in its path: it comes round and gets you.
        let (mut sky, mut rng) = sky_with_house_ahead(DRONE_ORBIT);
        sky.add_drone(&mut rng);
        sky.sleigh.z = sky.house.roof + DRONE_HEIGHT;
        sky.sleigh.speed = 0.0;
        let mut hit = false;
        for _ in 0..30 * 12 {
            sky.sleigh.speed = 0.0;
            sky.sleigh.z = sky.house.roof + DRONE_HEIGHT;
            hit |= sky.step(Fly::default(), 1.0 / 30.0, 0.0, &mut rng).contains(&SkyEvent::DroneHit);
        }
        assert!(hit);

        // Face it and flash: down it goes. Flash again straight off: recharging.
        let (mut sky, mut rng) = sky_with_house_ahead(60.0);
        sky.add_drone(&mut rng);
        let (x, y, _) = sky.drone_at().unwrap();
        let b = sky.sleigh.bearing_to(x, y);
        sky.sleigh.heading = (sky.sleigh.heading + b).rem_euclid(360.0);
        assert!(matches!(sky.zap(), Zap::Downed(..)));
        assert!(sky.drone.is_none());
        assert_eq!(sky.zap(), Zap::Recharging);

        // Facing away: a miss, and it's still up.
        let (mut sky, mut rng) = sky_with_house_ahead(60.0);
        sky.add_drone(&mut rng);
        let (x, y, _) = sky.drone_at().unwrap();
        let b = sky.sleigh.bearing_to(x, y);
        sky.sleigh.heading = (sky.sleigh.heading + b + 90.0).rem_euclid(360.0);
        assert_eq!(sky.zap(), Zap::Missed);
        assert!(sky.drone.is_some());
    }

    #[test]
    fn too_fast_bounces_and_too_low_crashes() {
        let (mut sky, mut rng) = sky_with_house_ahead(30.0);
        sky.sleigh.z = 10.0;
        sky.sleigh.speed = BOOST;
        let fly = Fly { boost: true, ..Fly::default() };
        let mut events = Vec::new();
        for _ in 0..90 {
            events.extend(sky.step(fly, 1.0 / 30.0, 0.0, &mut rng));
        }
        assert!(events.contains(&SkyEvent::Bounce), "{events:?}");
        assert!(!events.iter().any(|e| matches!(e, SkyEvent::Landed { .. })));

        let (mut sky, mut rng) = sky_with_house_ahead(30.0);
        sky.sleigh.z = 5.0;
        let mut events = Vec::new();
        for _ in 0..90 {
            events.extend(sky.step(Fly::default(), 1.0 / 30.0, 0.0, &mut rng));
        }
        assert!(events.contains(&SkyEvent::Crash), "{events:?}");
    }

    #[test]
    fn a_plane_on_a_collision_course_hits_unless_you_change_height() {
        for (climb, want_hit) in [(0.0, true), (1.0, false)] {
            let (mut sky, mut rng) = sky_with_house_ahead(5000.0);
            sky.plane_in = 0.0;
            let mut hit = false;
            let mut spawned = false;
            for _ in 0..(30 * 10) {
                let fly = Fly { climb, ..Fly::default() };
                for e in sky.step(fly, 1.0 / 30.0, 0.0, &mut rng) {
                    match e {
                        SkyEvent::Hit { kind: Kind::Plane, .. } => hit = true,
                        SkyEvent::Spawned { kind: Kind::Plane, .. } => {
                            spawned = true;
                            sky.plane_in = 1e9;
                            // A level one: the kind you have to dodge.
                            let z = sky.sleigh.z;
                            if let Some(p) = sky.hazards.last_mut() {
                                p.z = z;
                            }
                        }
                        _ => {}
                    }
                }
            }
            assert!(spawned);
            assert_eq!(hit, want_hit, "climb {climb}");
        }
    }

    #[test]
    fn bearings_are_relative_to_the_heading() {
        let s = Sleigh { x: 0.0, y: 0.0, z: 0.0, heading: 90.0, speed: 0.0, turning: 0.0 };
        assert!((s.bearing_to(10.0, 0.0)).abs() < 1e-9);
        assert!((s.bearing_to(0.0, 10.0) + 90.0).abs() < 1e-9);
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    #[test]
    fn angry_geese_turn_around_and_a_boost_outruns_them() {
        let mut rng = Rng::new(3);
        let mut sky = Sky::new(&mut rng);
        sky.calm = true;
        sky.geese_anger = 1.0;
        sky.push_house_out(5000.0);
        sky.sleigh.z = 60.0;
        sky.send(Kind::Geese, &mut rng);
        // Climb over them, then boost away level once they turn.
        let mut chased = false;
        let mut hit = false;
        for _ in 0..(30 * 30) {
            let fly = if chased { Fly { boost: true, ..Fly::default() } } else { Fly { climb: 1.0, ..Fly::default() } };
            let ev = sky.step(fly, 1.0 / 30.0, 0.0, &mut rng);
            chased |= ev.iter().any(|e| matches!(e, SkyEvent::Chasing { .. }));
            hit |= ev.iter().any(|e| matches!(e, SkyEvent::Hit { .. }));
        }
        assert!(chased && !hit);
    }

    #[test]
    fn the_reindeer_help_less_as_the_night_gets_busy() {
        assert_eq!(assist(0.0), 1.0);
        assert_eq!(assist(5.0), 1.0);
        assert!((assist(10.0) - 0.5).abs() < 1e-9);
        assert_eq!(assist(20.0), 0.0);
    }

    #[test]
    fn flying_through_a_star_gets_it_and_ignoring_it_lets_it_fade() {
        let mut rng = Rng::new(5);
        let mut sky = Sky::new(&mut rng);
        sky.calm = true;
        assert_eq!(sky.send_star(&mut rng), vec![SkyEvent::StarSpawned]);
        let s = sky.sleigh.clone();
        if let Some(st) = &mut sky.star {
            (st.x, st.y, st.z) = (s.x, s.y, s.z);
        }
        assert!(sky.step(Fly::default(), 1.0 / 30.0, 0.0, &mut rng).contains(&SkyEvent::StarGot));
        assert!(sky.star.is_none());
        sky.send_star(&mut rng);
        let mut gone = false;
        for _ in 0..(30 * 31) {
            gone |= sky.step(Fly::default(), 1.0 / 30.0, 0.0, &mut rng).contains(&SkyEvent::StarGone);
        }
        assert!(gone);
    }

    #[test]
    fn a_tap_nudges_and_a_hold_swings() {
        let mut rng = Rng::new(3);
        let mut sky = Sky::new(&mut rng);
        sky.calm = true;
        let start = sky.sleigh.heading;
        for _ in 0..3 {
            sky.step(Fly { turn: 1.0, ..Fly::default() }, 1.0 / 30.0, 0.0, &mut rng);
        }
        let tap = (sky.sleigh.heading - start).rem_euclid(360.0);
        assert!(tap < 2.0, "a tenth-second tap turned {tap} degrees");
        for _ in 0..30 {
            sky.step(Fly { turn: 1.0, ..Fly::default() }, 1.0 / 30.0, 0.0, &mut rng);
        }
        assert!((sky.sleigh.turning - TURN_RATE).abs() < 1e-9);
        sky.step(Fly::default(), 1.0 / 30.0, 0.0, &mut rng);
        assert_eq!(sky.sleigh.turning, 0.0);
    }

    #[test]
    fn no_traffic_before_the_first_delivery_and_no_family_twice_running() {
        let mut rng = Rng::new(4);
        let mut sky = Sky::new(&mut rng);
        for _ in 0..(30 * 60) {
            for e in sky.step(Fly { climb: 0.2, ..Fly::default() }, 1.0 / 30.0, 0.0, &mut rng) {
                assert!(!matches!(e, SkyEvent::Spawned { .. }), "{e:?}");
            }
        }
        let mut seen = vec![sky.house.family];
        for n in 1..10 {
            sky.take_off(&mut rng, n);
            assert!(!seen.contains(&sky.house.family), "{seen:?} then {}", sky.house.family);
            seen.push(sky.house.family);
        }
    }
}


/// Flies scripted pilots through many trips and prints how often the geese
/// get them: `cargo test --release --lib geese_tuning -- --ignored --nocapture`.
/// Planes are kept out of it.
#[cfg(test)]
mod geese_tuning {
    use super::*;
    use std::collections::HashMap;

    #[derive(Clone, Copy, PartialEq)]
    enum Dodge {
        Ignore,
        Climb,
        Turn,
    }

    #[derive(Clone, Copy)]
    struct Pilot {
        name: &'static str,
        dodge: Dodge,
        boosts: bool,
        /// Seconds from the spawn to the first move.
        react: (f64, f64),
        /// How long they hold Up, or hold the turn.
        hold: (f64, f64),
        /// Chance of thinking the flock's gone by while it's still in front.
        confused: f64,
    }

    struct Threat {
        id: u32,
        go: f64,
        hold: f64,
        /// Misjudging which side it's on, degrees.
        bias_side: f64,
        confused: bool,
        side: Option<f64>,
        done: bool,
        rearms: u32,
    }

    #[derive(Default)]
    struct Stats {
        flocks: u32,
        /// Hit on the first pass.
        hits: u32,
        chases: u32,
        /// Seconds of boosting it took to shake a chase, each time.
        shake: Vec<f64>,
        /// Chases still on after 6 s of boosting.
        unshaken: u32,
        /// How each chase ended in the end: shaken, caught you, gave up.
        ended: [u32; 3],
        trips: u32,
        trip_time: f64,
    }

    fn autopilot(sky: &Sky) -> Fly {
        let s = &sky.sleigh;
        let h = &sky.house;
        let d = sky.distance_to_house();
        let want = if d > 90.0 { h.roof + 22.0 } else { h.roof + 1.5 + (d - 8.0).max(0.0) / 82.0 * 20.5 };
        Fly {
            turn: (s.bearing_to(h.x, h.y) / 20.0).clamp(-1.0, 1.0),
            climb: ((want - s.z) / 5.0).clamp(-1.0, 1.0),
            brake: d < 60.0,
            boost: false,
        }
    }

    /// The autopilot, with the pilot dodging the nearest flock they've heard.
    /// Once they think it's gone by they head for the house again, and dodge
    /// again if they hear it come back in front.
    fn fly(sky: &Sky, p: &Pilot, t: f64, threats: &mut Vec<Threat>, me: &mut Rng) -> Fly {
        let mut fly = autopilot(sky);
        let s = &sky.sleigh;
        threats.retain(|th| sky.hazards.iter().any(|h| h.id == th.id && h.chase <= 0.0 && !h.missed));
        let mut near: Option<(f64, f64, usize)> = None;
        for (i, th) in threats.iter_mut().enumerate() {
            let h = sky.hazards.iter().find(|h| h.id == th.id).unwrap();
            let (dist, bearing) = (s.distance_to(h.x, h.y), s.bearing_to(h.x, h.y));
            if th.done && dist < 70.0 && bearing.abs() < 50.0 && th.rearms < 2 {
                th.done = false;
                th.rearms += 1;
                th.go = t + me.range(p.react.0, p.react.1);
                th.side = None;
            }
            if !th.done && t >= th.go && near.is_none_or(|n| dist < n.0) {
                near = Some((dist, bearing, i));
            }
        }
        let Some((dist, bearing, i)) = near else { return fly };
        let th = &mut threats[i];
        if (bearing.abs() > 100.0 && dist > 20.0) || (th.confused && dist < 25.0) {
            th.done = true;
            th.confused = false;
            return fly;
        }
        let into = t - th.go;
        match p.dodge {
            Dodge::Ignore => {}
            // Hold Up a while, then level off till it's gone by.
            Dodge::Climb => fly.climb = if into < th.hold { 1.0 } else { 0.0 },
            // Swing away a while, then straight on till it's gone by.
            Dodge::Turn => {
                let side = *th.side.get_or_insert_with(|| if bearing + th.bias_side >= 0.0 { -1.0 } else { 1.0 });
                fly.turn = if into < th.hold { side } else { 0.0 };
                fly.climb = 0.0;
                if into > th.hold + 3.0 {
                    th.done = true;
                }
            }
        }
        fly
    }

    fn take_off(sky: &mut Sky, rng: &mut Rng, me: &mut Rng, t: f64, chased: &mut HashMap<u32, f64>, n: u32) {
        sky.clear_hazards();
        sky.take_off(rng, n);
        sky.plane_in = f64::MAX;
        chased.clear();
        // Ready for them this time: boost off the roof.
        for id in sky.chasers() {
            chased.insert(id, t + me.range(0.3, 1.0));
        }
    }

    fn run(p: &Pilot, difficulty: f64, trips: u32, seed: u64) -> Stats {
        let mut rng = Rng::new(seed);
        let mut me = Rng::new(seed ^ 0xABCD);
        let mut sky = Sky::new(&mut rng);
        let mut st = Stats::default();
        let dt = 1.0 / 30.0;
        let mut t = 0.0;
        let mut trip_start = 0.0;
        let mut threats = Vec::new();
        // Chasing flock -> when the pilot starts boosting.
        let mut chased: HashMap<u32, f64> = HashMap::new();
        let mut chasing = std::collections::HashSet::new();
        // Seconds of boosting since this chase began, or since takeoff.
        let mut boosted = 0.0;
        take_off(&mut sky, &mut rng, &mut me, t, &mut chased, 1);
        while st.trips < trips {
            let mut f = fly(&sky, p, t, &mut threats, &mut me);
            let d = sky.distance_to_house();
            // Boost away level, and down to the roof once it's close.
            if p.boosts && d > YARD && chased.values().any(|&at| t >= at) {
                f.boost = true;
                boosted += dt;
                if d > 100.0 && f.climb < 0.0 {
                    f.climb = 0.0;
                }
            }
            let events = sky.step(f, dt, difficulty, &mut rng);
            t += dt;
            for e in events {
                match e {
                    SkyEvent::Spawned { id, kind: Kind::Geese } => {
                        st.flocks += 1;
                        threats.push(Threat {
                            id,
                            go: t + me.range(p.react.0, p.react.1),
                            hold: me.range(p.hold.0, p.hold.1),
                            bias_side: me.range(-25.0, 25.0),
                            confused: me.chance(p.confused),
                            side: None,
                            done: false,
                            rearms: 0,
                        });
                    }
                    SkyEvent::Hit { id, kind: Kind::Geese } => {
                        if chased.remove(&id).is_some() {
                            st.unshaken += (boosted >= 6.0) as u32;
                            st.ended[1] += chasing.remove(&id) as u32;
                        } else {
                            st.hits += 1;
                        }
                    }
                    SkyEvent::Chasing { id } => {
                        st.chases += 1;
                        if chased.is_empty() {
                            boosted = 0.0;
                        }
                        chased.insert(id, t + me.range(1.0, 1.5));
                        chasing.insert(id);
                    }
                    SkyEvent::Shook { id } => {
                        if chased.remove(&id).is_some() {
                            st.shake.push(boosted);
                        }
                        st.ended[0] += chasing.remove(&id) as u32;
                    }
                    SkyEvent::Landed { .. } => {
                        st.trips += 1;
                        st.trip_time += t - trip_start;
                        if boosted >= 6.0 {
                            st.unshaken += chased.len() as u32;
                        }
                        boosted = 0.0;
                        trip_start = t;
                        threats.clear();
                        take_off(&mut sky, &mut rng, &mut me, t, &mut chased, st.trips + 1);
                        let left = sky.chasers();
                        let before = chasing.len();
                        chasing.retain(|id| left.contains(id));
                        st.ended[2] += (before - chasing.len()) as u32;
                    }
                    _ => {}
                }
            }
            assert!(t - trip_start < 120.0, "{} stuck", p.name);
        }
        st
    }

    #[test]
    #[ignore]
    fn geese_tuning() {
        let quick = (0.9, 1.6);
        let pilots = [
            Pilot { name: "ignores them", dodge: Dodge::Ignore, boosts: false, react: quick, hold: (0.0, 0.0), confused: 0.0 },
            Pilot { name: "climber", dodge: Dodge::Climb, boosts: true, react: quick, hold: (0.8, 2.5), confused: 0.1 },
            Pilot { name: "climber, timid", dodge: Dodge::Climb, boosts: true, react: quick, hold: (0.5, 1.2), confused: 0.15 },
            Pilot { name: "climber, slow", dodge: Dodge::Climb, boosts: true, react: (1.4, 2.2), hold: (0.8, 2.0), confused: 0.15 },
            Pilot { name: "turner", dodge: Dodge::Turn, boosts: true, react: quick, hold: (1.0, 2.5), confused: 0.0 },
            Pilot { name: "turner, brief", dodge: Dodge::Turn, boosts: true, react: quick, hold: (0.5, 1.2), confused: 0.0 },
            Pilot { name: "climber, never boosts", dodge: Dodge::Climb, boosts: false, react: quick, hold: (0.8, 2.5), confused: 0.1 },
        ];
        println!("{:<22} {:>4} {:>6} {:>7} {:>6}  {:<22} {:>8}  {:<20} {:>6}", "pilot", "diff", "flocks", "dodged", "chases", "boost to shake p10-p90", "in 6 s", "shaken/caught/gave up", "trip");
        for p in &pilots {
            for diff in [1.0, 6.0, 12.0] {
                let s = run(p, diff, 2000, 11 + diff as u64);
                let mut shake = s.shake.clone();
                shake.sort_by(|a, b| a.total_cmp(b));
                let q = |f: f64| shake.get((shake.len() as f64 * f) as usize).copied().unwrap_or(f64::NAN);
                let quick = shake.iter().filter(|&&x| x <= 6.0).count() as f64;
                let pc = |n: f64, of: f64| 100.0 * n / of.max(1.0);
                let ended = s.ended.iter().sum::<u32>() as f64;
                println!(
                    "{:<22} {:>4} {:>6} {:>6.1}% {:>6}  {:>4.1} s ({:.1}-{:.1})       {:>7.0}%  {:>4.0}% /{:>4.0}% /{:>4.0}% {:>5.1}s",
                    p.name,
                    diff,
                    s.flocks,
                    pc((s.flocks - s.hits) as f64, s.flocks as f64),
                    s.chases,
                    q(0.5),
                    q(0.1),
                    q(0.9),
                    pc(quick, shake.len() as f64 + s.unshaken as f64),
                    pc(s.ended[0] as f64, ended),
                    pc(s.ended[1] as f64, ended),
                    pc(s.ended[2] as f64, ended),
                    s.trip_time / s.trips as f64,
                );
            }
        }
    }

    /// Every roof, every height you'd come in to land at, and the whole way
    /// in: no branches. Below the roof out there, branches.
    #[test]
    fn landing_never_sets_off_the_trees() {
        let mut rng = Rng::new(3);
        let mut sky = Sky::new(&mut rng);
        for roof in [6.0, 7.0, 8.0, 9.0, 10.0] {
            sky.house.roof = roof;
            for d in 0..110 {
                sky.sleigh.x = sky.house.x + d as f64;
                sky.sleigh.y = sky.house.y;
                for above in [0.0, 1.0, 2.0, LAND_WINDOW, 10.0] {
                    sky.sleigh.z = roof + above;
                    assert!(!sky.near_trees(), "roof {roof}, {d} m out, {above} up");
                }
                sky.sleigh.z = TREETOPS + 1.0;
                assert_eq!(sky.near_trees(), d as f64 > YARD, "{d} m out");
            }
        }
    }

    /// Out over the town, straight down at full speed, there's time to climb.
    #[test]
    fn the_trees_warn_you_in_time() {
        let mut rng = Rng::new(3);
        let mut sky = Sky::new(&mut rng);
        sky.sleigh.x = sky.house.x + 300.0;
        sky.sleigh.y = sky.house.y;
        sky.sleigh.z = LOW_WARNING;
        assert!(!sky.near_trees());
        sky.sleigh.z = LOW_WARNING - 0.1;
        assert!(sky.near_trees());
        const { assert!((LOW_WARNING - TREETOPS) / CLIMB_RATE >= 0.9) };
    }
}
