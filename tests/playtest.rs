//! An ear-only playtester: flies the sleigh from what a player hears and is
//! told, never from the game's numbers, and reports how hard that is.
//! Run: cargo test --test playtest -- --ignored --nocapture
//! (PLAYTEST_SEEDS=50 flights per scenario, PLAYTEST_ONLY=<name part> picks
//! scenarios, PLAYTEST_TRACE=<seed> prints a flight, PLAYTEST_FAILS=1 lists
//! the seeds that never landed.)
//!
//! The bot hears the chimney's pan and whether it's muffled (behind), the
//! pings' pitch and the chime, the yard sound and what's spoken. It reacts
//! late (0.3-0.5 s), hears pan fuzzily, holds and taps keys, and asks for
//! status every 8-10 s. The probe is read only to score the flight (and,
//! in the "exact" scenarios, to hand it one cue perfectly, to see which
//! cue is the hard one).

use christmas::play::{Play, Probe, Stage};
use christmas::sky;
use christmas::{ChristmasGame, Mode};
use hearken::{Call, Headless, InputEvent, Key};
use std::collections::{HashMap, VecDeque};

const DT: f64 = 1.0 / 30.0;

// -- a small deterministic rng for the player's own noise --------------------

struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
    fn gauss(&mut self) -> f64 {
        let (u, v) = (self.next().max(1e-12), self.next());
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
}

// -- who's playing ------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Human {
    /// Seconds from hearing to pressing, drawn per flight in this range.
    pub delay: (f64, f64),
    /// Pan below this sounds centered.
    pub dead_zone: f64,
    /// How wobbly a pan reading is.
    pub pan_noise: f64,
    /// A muffled-behind lowpass below this many Hz is heard as behind.
    pub behind_hz: f64,
    /// Seconds between status checks.
    pub tab_every: (f64, f64),
    /// Seconds a tap holds a key.
    pub tap: f64,
    /// Semitones of error in judging a ping's pitch against the remembered
    /// pitch of the roof (25 m an octave: 1 semitone is about 2 m).
    pub pitch_noise_m: f64,
    /// Height over the roof to cruise at, from status.
    pub cruise_above: f64,
    /// Holds Down until the chime, rather than stepping down by ear.
    pub hold_to_chime: bool,
    /// Brakes on reaching the yard; otherwise only once the pings are fast.
    pub brakes_at_yard: bool,
    /// Never touches the brake.
    pub never_brakes: bool,
    /// Brakes only once the chimney sounds close (loud), not on the yard or pings.
    pub brakes_when_loud: bool,
    /// Sets a cruising height from status; otherwise starts down only on the pings.
    pub tab_heights: bool,
    /// Taps for small corrections; otherwise holds a turn till it sounds centered.
    pub taps: bool,
}

pub const TYPICAL: Human = Human {
    delay: (0.3, 0.5),
    dead_zone: 0.08,
    pan_noise: 0.04,
    behind_hz: 9000.0,
    tab_every: (8.0, 10.0),
    tap: 0.12,
    pitch_noise_m: 3.0,
    cruise_above: 16.0,
    hold_to_chime: false,
    brakes_at_yard: true,
    never_brakes: false,
    brakes_when_loud: false,
    tab_heights: false,
    taps: true,
};

pub const NOVICE: Human = Human {
    delay: (0.45, 0.6),
    dead_zone: 0.12,
    pan_noise: 0.06,
    pitch_noise_m: 4.0,
    ..TYPICAL
};

pub const EXPERT: Human = Human {
    delay: (0.25, 0.35),
    dead_zone: 0.05,
    pan_noise: 0.03,
    pitch_noise_m: 2.0,
    ..TYPICAL
};

/// Which parts the bot is handed exactly, to tell which part is hard.
#[derive(Clone, Copy, Debug, Default)]
pub struct Oracle {
    pub bearing: bool,
    pub height: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Scenario {
    pub name: &'static str,
    /// Houses already delivered: how far into an Endless night.
    pub delivered: u32,
    pub human: Human,
    pub oracle: Oracle,
    pub seconds: f64,
}

// -- what one flight came to --------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub landed: Option<f64>,
    pub bounces: u32,
    pub crashes: u32,
    pub treetops: u32,
    pub planes: u32,
    pub geese: u32,
    /// Closest approaches inside 35 m that didn't land.
    pub passes: u32,
    /// ...of which never came within the roof radius.
    pub miss_wide: u32,
    /// ...of which were over the roof but too high the whole time.
    pub miss_high: u32,
    /// ...of which were over the roof but below it (a crash) at some point.
    pub miss_low: u32,
    pub first_ping: Option<f64>,
    pub first_yard: Option<f64>,
    pub flown: f64,
    /// Seconds with the house behind (|bearing| > 90) after reaching the yard.
    pub behind_after_yard: f64,
    /// Seconds from the yard to touchdown (or the end).
    pub yard_to_land: Option<f64>,
    /// Lowest height over the roof while in the yard.
    pub lowest_in_yard: f64,
    /// Seconds in the yard, and of those, in the landing window.
    pub yard_seconds: f64,
    pub window_seconds: f64,
}

// -- what the ears pick up ---------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
struct Percept {
    t: f64,
    /// The chimney loop, if playing: its pan, its lowpass in Hz and its gain.
    beacon: Option<(f64, f64, f64)>,
    /// An on-course cue, if the game plays one.
    on_course: bool,
}

#[derive(Clone, Debug)]
enum Heard {
    Ping { chime: bool, pitch: f64 },
    Yard,
    Bounce,
    Crash,
    Treetops,
    Low,
    Land,
    Said(String),
}

struct Ears {
    mixes: HashMap<u64, hearken::Mix>,
    beacon: Option<u64>,
    on_course: Option<u64>,
}

impl Ears {
    fn new() -> Ears {
        Ears { mixes: HashMap::new(), beacon: None, on_course: None }
    }

    /// Everything played since the last frame, as heard.
    fn listen(&mut self, h: &mut Headless<ChristmasGame>) -> (Percept, Vec<Heard>) {
        let mut heard = Vec::new();
        let mut pings = Vec::new();
        for call in h.sounds.calls() {
            match call {
                Call::Play { channel, key, mix, looping, .. } => {
                    let ch = channel as u64;
                    match key.as_str() {
                        "sfx/chimney" if looping => self.beacon = Some(ch),
                        "sfx/on_course" if looping => self.on_course = Some(ch),
                        "sfx/alt" => pings.push((ch, false)),
                        "sfx/alt_good" => pings.push((ch, true)),
                        "sfx/yard" => heard.push(Heard::Yard),
                        "sfx/bounce" => heard.push(Heard::Bounce),
                        "sfx/crash" => heard.push(Heard::Crash),
                        "sfx/treetops" => heard.push(Heard::Treetops),
                        "sfx/low" => heard.push(Heard::Low),
                        "sfx/land" => heard.push(Heard::Land),
                        _ => {}
                    }
                    self.mixes.insert(ch, mix);
                }
                Call::SetMix { channel, mix, .. } | Call::SetMixRamped { channel, mix, .. } => {
                    self.mixes.insert(channel as u64, mix);
                }
                Call::Stop { channel, .. } | Call::Release { channel, .. } => {
                    let ch = channel as u64;
                    if self.beacon == Some(ch) {
                        self.beacon = None;
                    }
                    if self.on_course == Some(ch) {
                        self.on_course = None;
                    }
                    self.mixes.remove(&ch);
                }
                _ => {}
            }
        }
        for (ch, chime) in pings {
            let pitch = self.mixes.get(&ch).map_or(1.0, |m| m.pitch as f64);
            heard.push(Heard::Ping { chime, pitch });
        }
        for line in h.spoken() {
            heard.push(Heard::Said(line));
        }
        h.clear();
        let beacon = self.beacon.and_then(|ch| self.mixes.get(&ch)).map(|m| {
            (m.pan as f64, m.lowpass_hz.map_or(20000.0, |hz| hz as f64), m.gain as f64)
        });
        let on_course = self
            .on_course
            .and_then(|ch| self.mixes.get(&ch))
            .is_some_and(|m| m.gain > 0.05);
        (Percept { t: 0.0, beacon, on_course }, heard)
    }
}

// -- reading the status line --------------------------------------------------

/// The clock direction in degrees (right positive) from "... 140 meters at
/// 2 o'clock ...", "straight ahead" or "behind you".
fn parse_clock(line: &str) -> Option<f64> {
    if line.contains("straight ahead") {
        return Some(0.0);
    }
    if line.contains("behind you") {
        return Some(180.0);
    }
    let i = line.find(" o'clock")?;
    let num = line[..i].rsplit(' ').next()?;
    let h: f64 = num.parse().ok()?;
    let deg = h * 30.0;
    Some(if deg > 180.0 { deg - 360.0 } else { deg })
}

/// "20 meters above their roof" as 20, "3 meters below their roof" as -3.
fn parse_above(line: &str) -> Option<f64> {
    for (word, sign) in [(" above their roof", 1.0), (" below their roof", -1.0)] {
        if let Some(i) = line.find(word) {
            let before = &line[..i];
            let b = before.strip_suffix(" meters").or_else(|| before.strip_suffix(" meter"))?;
            let num = b.rsplit(' ').next()?;
            return num.parse::<f64>().ok().map(|v| v * sign);
        }
    }
    None
}

// -- the player ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Dir {
    Neg,
    Pos,
}

struct Player {
    hu: Human,
    oracle: Oracle,
    noise: Noise,
    delay: f64,
    behind_hz: f64,
    /// Percepts, oldest first, for acting on what was heard `delay` ago.
    seen: VecDeque<Percept>,
    /// Things heard, with when the player takes them in.
    inbox: VecDeque<(f64, Heard)>,
    // Turning.
    turn: Option<Dir>,
    turn_until: f64,
    turn_next: f64,
    side_hint: Dir,
    // Height.
    climb: Option<Dir>,
    climb_until: f64,
    est_above: Option<f64>,
    est_fresh: bool,
    pinging: bool,
    last_ping_at: f64,
    prev_ping_at: f64,
    last_was_chime: bool,
    last_vertical: Option<Dir>,
    dodge_until: f64,
    // Speed.
    brake: bool,
}

impl Player {
    fn new(hu: Human, oracle: Oracle, seed: u64) -> Player {
        let mut noise = Noise(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let delay = noise.range(hu.delay.0, hu.delay.1);
        let behind_hz = hu.behind_hz * noise.range(0.8, 1.2);
        Player {
            hu,
            oracle,
            noise,
            delay,
            behind_hz,
            seen: VecDeque::new(),
            inbox: VecDeque::new(),
            turn: None,
            turn_until: 0.0,
            turn_next: 0.0,
            side_hint: Dir::Pos,
            climb: None,
            climb_until: 0.0,
            est_above: None,
            est_fresh: false,
            pinging: false,
            last_ping_at: -10.0,
            prev_ping_at: -10.0,
            last_was_chime: false,
            last_vertical: None,
            dodge_until: 0.0,
            brake: false,
        }
    }

    fn take_in(&mut self, t: f64, p: Percept, heard: Vec<Heard>) {
        self.seen.push_back(Percept { t, ..p });
        while self.seen.len() > 2 && self.seen[1].t <= t - self.delay {
            self.seen.pop_front();
        }
        for e in heard {
            // Speech takes a moment to get to the part that matters.
            let lag = match &e {
                Heard::Said(s) if s.contains(" their roof") => self.delay + 1.2,
                Heard::Said(_) => self.delay + 0.6,
                _ => self.delay,
            };
            self.inbox.push_back((t + lag, e));
        }
    }

    /// The beacon as heard `delay` ago, with the ear's wobble.
    fn beacon(&mut self) -> Option<(f64, bool, bool)> {
        let p = *self.seen.front()?;
        let (pan, lp, gain) = p.beacon?;
        if self.hu.brakes_when_loud && gain > 0.45 {
            self.brake = true;
        }
        let pan = (pan + self.noise.gauss() * self.hu.pan_noise).clamp(-1.0, 1.0);
        Some((pan, lp < self.behind_hz, p.on_course))
    }

    /// The keys to hold this frame. `truth` is (bearing,
    /// above roof, distance), read only by the oracle scenarios.
    fn decide(&mut self, t: f64, truth: (f64, f64, f64)) -> Vec<Key> {
        while self.inbox.front().is_some_and(|(at, _)| *at <= t) {
            let (_, e) = self.inbox.pop_front().unwrap();
            self.hear(t, e);
        }
        // There's no status key any more: the "Lost?" nudge is all the
        // spoken help a flight gets.
        if self.pinging && t - self.last_ping_at > 1.5 {
            self.pinging = false;
            self.brake = false;
        }
        self.steer(t, truth);
        self.height(t, truth);

        let mut keys = Vec::new();
        if let Some(d) = self.turn {
            keys.push(if d == Dir::Pos { Key::Right } else { Key::Left });
        }
        if let Some(d) = self.climb {
            keys.push(if d == Dir::Pos { Key::Up } else { Key::Down });
        }
        if self.brake && !self.hu.never_brakes {
            keys.push(Key::Z);
        }
        keys
    }

    fn hear(&mut self, t: f64, e: Heard) {
        match e {
            Heard::Said(s) => {
                if s.contains(" their roof") || s.contains("First stop:") || s.starts_with("Next:") {
                    if let Some(clock) = parse_clock(&s) {
                        if clock.abs() > 15.0 {
                            self.side_hint = if clock > 0.0 { Dir::Pos } else { Dir::Neg };
                        }
                    }
                    if let Some(a) = parse_above(&s) {
                        self.est_above = Some(a);
                        self.est_fresh = true;
                    }
                } else if s.starts_with("Plane") || s.starts_with("Geese") {
                    let up = s.contains("below you") || s.contains("right at your height");
                    self.climb = Some(if up { Dir::Pos } else { Dir::Neg });
                    let len = self.noise.range(1.0, 1.4);
                    self.climb_until = t + len;
                    self.dodge_until = t + len;
                    if let Some(a) = self.est_above.as_mut() {
                        *a += if up { 10.0 * len } else { -10.0 * len };
                    }
                }
            }
            Heard::Ping { chime, pitch } => {
                self.pinging = true;
                self.last_ping_at = t;
                if chime {
                    self.last_was_chime = true;
                    self.est_above = Some(2.0);
                    self.est_fresh = true;
                    if t >= self.dodge_until {
                        self.climb = None;
                        self.climb_until = 0.0;
                    }
                    return;
                }
                // The game's pings rise an octave every 25 m over the roof.
                let octave = 25.0;
                let semis = 12.0 * pitch.log2() + self.noise.gauss() * self.hu.pitch_noise_m / 2.08;
                let mut judged = octave * semis / 12.0;
                // The chime went away while moving: you went through the window.
                if self.last_was_chime {
                    match self.last_vertical {
                        Some(Dir::Neg) => judged = judged.min(-1.0),
                        Some(Dir::Pos) => judged = judged.max(5.0),
                        None => {}
                    }
                }
                self.last_was_chime = false;
                self.est_above = Some(judged);
                self.est_fresh = true;
                if self.climb_until > t + 5.0 {
                    self.climb_until = 0.0;
                }
                // Pings this quick: the house is close.
                if !self.hu.brakes_at_yard && !self.hu.brakes_when_loud && t - self.prev_ping_at < 0.3 {
                    self.brake = true;
                }
                self.prev_ping_at = t;
            }
            Heard::Yard => self.brake |= self.hu.brakes_at_yard,
            Heard::Bounce | Heard::Crash => {
                self.climb = Some(Dir::Pos);
                self.climb_until = t + 0.4;
                self.est_above = None;
            }
            Heard::Treetops => self.est_above = None,
            Heard::Low => {
                if t >= self.dodge_until {
                    self.climb = Some(Dir::Pos);
                    self.climb_until = t + 0.6;
                }
            }
            Heard::Land => {}
        }
    }

    fn steer(&mut self, t: f64, truth: (f64, f64, f64)) {
        if t < self.turn_next {
            if t >= self.turn_until {
                self.turn = None;
            }
            return;
        }
        let heard = if self.oracle.bearing {
            let b = truth.0.to_radians();
            Some((b.sin(), b.cos() < -0.3, false))
        } else {
            self.beacon()
        };
        let Some((pan, behind, on_course)) = heard else {
            self.turn = None;
            return;
        };
        let toward = if pan > 0.0 { Dir::Pos } else { Dir::Neg };
        if behind {
            let d = if pan.abs() > 0.25 { toward } else { self.side_hint };
            self.side_hint = d;
            self.turn = Some(d);
            self.turn_until = f64::MAX;
            self.turn_next = t + 0.1;
        } else if on_course {
            self.turn = None;
            self.turn_next = t + 0.1;
        } else if pan.abs() > 0.35 {
            self.side_hint = toward;
            self.turn = Some(toward);
            self.turn_until = f64::MAX;
            self.turn_next = t + 0.1;
        } else if pan.abs() > self.hu.dead_zone && !self.hu.taps {
            self.side_hint = toward;
            self.turn = Some(toward);
            self.turn_until = f64::MAX;
            self.turn_next = t + 0.1;
        } else if pan.abs() > self.hu.dead_zone {
            self.side_hint = toward;
            self.turn = Some(toward);
            self.turn_until = t + self.hu.tap;
            self.turn_next = t + self.hu.tap + self.delay;
        } else {
            self.turn = None;
            self.turn_next = t + 0.1;
        }
    }

    fn height(&mut self, t: f64, truth: (f64, f64, f64)) {
        if t < self.climb_until {
            if let Some(d) = self.climb {
                self.last_vertical = Some(d);
            }
            return;
        }
        self.climb = None;
        if t < self.dodge_until {
            return;
        }
        let (est, fresh, pinging) = if self.oracle.height {
            (truth.1, true, truth.2 < 110.0)
        } else {
            match self.est_above {
                Some(e) => (e, self.est_fresh, self.pinging),
                None => return,
            }
        };
        if !fresh {
            return;
        }
        self.est_fresh = false;
        let (dir, len) = if pinging {
            // On the pings: down in steps till the chime.
            if self.last_was_chime && !self.oracle.height || (0.0..=4.0).contains(&est) {
                return;
            }
            let hold = self.hu.hold_to_chime && !self.oracle.height;
            if est > 12.0 {
                (Dir::Neg, if hold { 99.0 } else { 0.6 })
            } else if est > 4.0 {
                (Dir::Neg, if hold { 99.0 } else { 0.2 })
            } else {
                (Dir::Pos, 0.2)
            }
        } else if !self.hu.tab_heights && !self.oracle.height {
            return;
        } else {
            // Cruising: hold a comfortable height from the last status.
            let off = est - self.hu.cruise_above;
            if off.abs() <= 4.0 {
                return;
            }
            let len = (off.abs() / 10.0 * self.noise.range(0.8, 1.2)).min(3.0);
            (if off > 0.0 { Dir::Neg } else { Dir::Pos }, len)
        };
        self.climb = Some(dir);
        self.climb_until = t + len;
        self.last_vertical = Some(dir);
        if let Some(a) = self.est_above.as_mut() {
            *a += if dir == Dir::Pos { 10.0 * len.min(1.0) } else { -10.0 * len.min(1.0) };
        }
    }
}

// -- one flight ---------------------------------------------------------------

pub fn fly(seed: u64, sc: &Scenario) -> Outcome {
    let probe = Probe::default();
    let mut play = Play::with_seed(Mode::Endless, Some(seed)).with_probe(probe.clone());
    play.run.delivered = sc.delivered;
    let mut h = Headless::new((), play);
    let mut ears = Ears::new();
    let mut me = Player::new(sc.human, sc.oracle, seed);
    let mut held: Vec<Key> = Vec::new();
    let mut out = Outcome { lowest_in_yard: f64::MAX, ..Outcome::default() };
    // On a pass: closest distance, was it in the window over the roof, was it below.
    let mut near: Option<(f64, bool, bool)> = None;
    let mut t = 0.0;
    while t < sc.seconds {
        let (percept, heard) = ears.listen(&mut h);
        let mut out_of_hearts = false;
        for e in &heard {
            match e {
                Heard::Bounce => out.bounces += 1,
                Heard::Crash => out.crashes += 1,
                Heard::Treetops => {
                    out.treetops += 1;
                    if std::env::var("PLAYTEST_TREES").is_ok() {
                        let p = probe.borrow();
                        println!("  trees: seed {seed} t {t:.1} d {:.0} bearing {:.0}", p.distance, p.bearing);
                    }
                }
                Heard::Said(s) if s.starts_with("Clipped by a plane") => out.planes += 1,
                Heard::Said(s) if s.starts_with("Right through the geese") => out.geese += 1,
                Heard::Yard if out.first_yard.is_none() => out.first_yard = Some(t),
                Heard::Ping { .. } if out.first_ping.is_none() => out.first_ping = Some(t),
                _ => {}
            }
            if let Heard::Said(s) = e {
                out_of_hearts |= s.contains("last heart");
            }
        }
        let snap = probe.borrow().clone();
        if snap.stage != Some(Stage::Flying) {
            if matches!(snap.stage, Some(Stage::Down | Stage::Inside)) {
                out.landed = Some(t);
            }
            break;
        }
        if out_of_hearts {
            break;
        }
        // Scoring the approach, from the probe.
        let d = snap.distance;
        if out.first_yard.is_some() && snap.bearing.abs() > 90.0 {
            out.behind_after_yard += DT;
        }
        if d < 60.0 {
            out.lowest_in_yard = out.lowest_in_yard.min(snap.above_roof);
            out.yard_seconds += DT;
            if (0.0..=sky::LAND_WINDOW).contains(&snap.above_roof) {
                out.window_seconds += DT;
            }
        }
        if d < 35.0 {
            let n = near.get_or_insert((d, false, false));
            n.0 = n.0.min(d);
            if d < sky::ROOF_RADIUS {
                n.1 |= snap.above_roof <= sky::LAND_WINDOW;
                n.2 |= snap.above_roof < 0.0;
            }
        }
        if let Some((m, not_high, low)) = near {
            if d > m + 10.0 || d > 35.0 {
                out.passes += 1;
                if m > sky::ROOF_RADIUS {
                    out.miss_wide += 1;
                } else if low {
                    out.miss_low += 1;
                } else if !not_high {
                    out.miss_high += 1;
                }
                near = None;
            }
        }

        let trace = std::env::var("PLAYTEST_TRACE").ok().and_then(|v| v.parse::<u64>().ok()) == Some(seed);
        if trace {
            for e in &heard {
                println!("{t:6.2} heard {e:?}");
            }
        }
        me.take_in(t, percept, heard);
        let want = me.decide(t, (snap.bearing, snap.above_roof, d));
        if trace && (t * 30.0).round() as i64 % 6 == 0 {
            let gains: Vec<String> = ears
                .mixes
                .values()
                .filter(|m| m.gain > 0.0)
                .map(|m| format!("{:.2}", m.gain))
                .collect();
            println!(
                "{t:6.2} d {d:6.1} bearing {:6.1} above {:5.1} beacon {:?} keys {want:?} gains {gains:?}",
                snap.bearing, snap.above_roof, percept.beacon
            );
        }
        if want == [Key::Tab] {
            h.press(Key::Tab);
            h.send(InputEvent::key_up(Key::Tab));
        } else {
            for k in held.clone() {
                if !want.contains(&k) {
                    h.send(InputEvent::key_up(k));
                }
            }
            for k in &want {
                if !held.contains(k) {
                    h.send(InputEvent::key(*k));
                }
            }
            held = want;
        }
        h.frame(DT);
        t += DT;
    }
    out.flown = t;
    out.yard_to_land = out.first_yard.map(|y| out.landed.unwrap_or(t) - y);
    out
}

// -- many flights -------------------------------------------------------------

pub fn seeds() -> u64 {
    std::env::var("PLAYTEST_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(50)
}

fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

/// Flies `seeds()` flights and prints one line of totals.
pub fn report(sc: &Scenario) {
    let n = seeds();
    let runs: Vec<Outcome> = (1..=n).map(|s| fly(s * 7919 + 13, sc)).collect();
    if std::env::var("PLAYTEST_FAILS").is_ok() {
        for (i, o) in runs.iter().enumerate() {
            if o.landed.is_none() {
                println!("  failed seed {}: {o:?}", (i as u64 + 1) * 7919 + 13);
            }
        }
    }
    let nf = n as f64;
    let within = |s: f64| runs.iter().filter(|o| o.landed.is_some_and(|t| t <= s)).count() as f64 / nf;
    let minutes: f64 = runs.iter().map(|o| o.flown).sum::<f64>() / 60.0;
    let per = |f: fn(&Outcome) -> u32| runs.iter().map(f).sum::<u32>() as f64 / nf;
    let landed: Vec<&Outcome> = runs.iter().filter(|o| o.landed.is_some()).collect();
    let never_yard = runs.iter().filter(|o| o.landed.is_none() && o.first_yard.is_none()).count();
    println!(
        "{:<30} land<=60s {:>3.0}% <=120s {:>3.0}% median {:>5.1}s (yard->land {:>4.1}s) | per flight: passes {:.2} [wide {:.2} high {:.2} low {:.2}] bounce {:.2} crash {:.2} trees {:.2} | hits/min plane {:.2} geese {:.2} | in window {:>3.0}% of yard time, lowest in yard {:.1} m (below roof in {:.0}% of flights) | yard at {:>4.1}s, house behind after yard {:.1}s, never reached yard {}",
        sc.name,
        within(60.0) * 100.0,
        within(sc.seconds) * 100.0,
        median(landed.iter().filter_map(|o| o.landed).collect()),
        median(landed.iter().filter_map(|o| o.yard_to_land).collect()),
        per(|o| o.passes),
        per(|o| o.miss_wide),
        per(|o| o.miss_high),
        per(|o| o.miss_low),
        per(|o| o.bounces),
        per(|o| o.crashes),
        per(|o| o.treetops),
        runs.iter().map(|o| o.planes).sum::<u32>() as f64 / minutes,
        runs.iter().map(|o| o.geese).sum::<u32>() as f64 / minutes,
        100.0 * runs.iter().map(|o| o.window_seconds).sum::<f64>() / runs.iter().map(|o| o.yard_seconds).sum::<f64>().max(1e-9),
        median(runs.iter().filter(|o| o.yard_seconds > 0.0).map(|o| o.lowest_in_yard).collect()),
        100.0 * runs.iter().filter(|o| o.yard_seconds > 0.0 && o.lowest_in_yard < 0.0).count() as f64 / nf,
        median(runs.iter().filter_map(|o| o.first_yard).collect()),
        runs.iter().map(|o| o.behind_after_yard).sum::<f64>() / nf,
        never_yard,
    );
}

fn scenario(name: &'static str, delivered: u32, human: Human, oracle: Oracle) -> Scenario {
    Scenario { name, delivered, human, oracle, seconds: 120.0 }
}

#[test]
#[ignore]
fn playtest_by_ear() {
    let ear = Oracle::default();
    let scenarios = [
        scenario("house 1, typical ear", 0, TYPICAL, ear),
        scenario("house 1, novice ear", 0, NOVICE, ear),
        scenario("house 1, expert ear", 0, EXPERT, ear),
        scenario("house 1, exact bearing", 0, TYPICAL, Oracle { bearing: true, height: false }),
        scenario("house 1, exact height", 0, TYPICAL, Oracle { bearing: false, height: true }),
        scenario("house 1, exact both", 0, TYPICAL, Oracle { bearing: true, height: true }),
        scenario("house 5, typical ear", 4, TYPICAL, ear),
    ];
    let only = std::env::var("PLAYTEST_ONLY").ok();
    for sc in scenarios {
        if only.as_deref().is_none_or(|o| sc.name.contains(o)) {
            report(&sc);
        }
    }
}

/// A player nearer to how a first-timer plays: can't tell front from
/// back till it's well muffled, judges height from pitch only roughly,
/// holds Down till the chime, and brakes late.
pub const REALISTIC: Human = Human {
    behind_hz: 5000.0,
    pitch_noise_m: 6.0,
    hold_to_chime: true,
    brakes_at_yard: false,
    tap: 0.15,
    ..TYPICAL
};

/// Which of a player's limits makes the approach hard: each line changes one.
#[test]
#[ignore]
fn playtest_sweep() {
    let ear = Oracle::default();
    let one = |name, human| scenario(name, 0, human, ear);
    let scenarios = [
        one("typical", TYPICAL),
        one("behind only when muffled", Human { behind_hz: 5000.0, ..TYPICAL }),
        one("rough pitch (6 m)", Human { pitch_noise_m: 6.0, ..TYPICAL }),
        one("holds Down to the chime", Human { hold_to_chime: true, ..TYPICAL }),
        one("brakes late", Human { brakes_at_yard: false, ..TYPICAL }),
        one("slow reactions (0.6 s)", Human { delay: (0.55, 0.65), ..TYPICAL }),
        one("wide dead zone (0.15)", Human { dead_zone: 0.15, ..TYPICAL }),
        one("holds turns, no taps", Human { taps: false, ..TYPICAL }),
        one("never brakes", Human { never_brakes: true, ..TYPICAL }),
        one("holds turns, never brakes", Human { taps: false, never_brakes: true, ..TYPICAL }),
        one("realistic", REALISTIC),
        one("realistic, holds turns", Human { taps: false, ..REALISTIC }),
        one("realistic, holds, no brake", Human { taps: false, never_brakes: true, ..REALISTIC }),
        scenario("realistic, exact bearing", 0, REALISTIC, Oracle { bearing: true, height: false }),
        scenario("realistic, exact height", 0, REALISTIC, Oracle { bearing: false, height: true }),
    ];
    let only = std::env::var("PLAYTEST_ONLY").ok();
    for sc in scenarios {
        if only.as_deref().is_none_or(|o| sc.name.contains(o)) {
            report(&sc);
        }
    }
}

/// How fine an ear the approach needs: where success falls off.
#[test]
#[ignore]
fn playtest_limits() {
    let ear = Oracle::default();
    let r = REALISTIC;
    let scenarios = [
        scenario("dead zone 0.25 (~14 deg)", 0, Human { dead_zone: 0.25, ..r }, ear),
        scenario("dead zone 0.35 (~20 deg)", 0, Human { dead_zone: 0.35, ..r }, ear),
        scenario("dead zone 0.5 (~30 deg)", 0, Human { dead_zone: 0.5, ..r }, ear),
        scenario("pan noise 0.1", 0, Human { pan_noise: 0.1, ..r }, ear),
        scenario("pan noise 0.2", 0, Human { pan_noise: 0.2, ..r }, ear),
        scenario("pitch noise 10 m", 0, Human { pitch_noise_m: 10.0, ..r }, ear),
        scenario("pitch noise 15 m", 0, Human { pitch_noise_m: 15.0, ..r }, ear),
        scenario("dz .25 + pan .1 + pitch 10", 0, Human { dead_zone: 0.25, pan_noise: 0.1, pitch_noise_m: 10.0, ..r }, ear),
    ];
    let only = std::env::var("PLAYTEST_ONLY").ok();
    for sc in scenarios {
        if only.as_deref().is_none_or(|o| sc.name.contains(o)) {
            report(&sc);
        }
    }
}

/// The players a fix has to work for, and how far into the night.
pub fn profiles() -> Vec<(&'static str, Human, u32)> {
    let novice = Human { delay: NOVICE.delay, dead_zone: NOVICE.dead_zone, pan_noise: NOVICE.pan_noise, ..REALISTIC };
    vec![
        ("A realistic", REALISTIC, 0),
        ("B brakes when loud", Human { brakes_when_loud: true, ..REALISTIC }, 0),
        ("C no status heights", Human { tab_heights: false, brakes_when_loud: true, ..REALISTIC }, 0),
        ("D holds turns, late brake", Human { taps: false, brakes_when_loud: true, tab_heights: false, ..REALISTIC }, 0),
        ("E never brakes", Human { never_brakes: true, ..REALISTIC }, 0),
        ("F novice ears, late brake", Human { brakes_when_loud: true, ..novice }, 0),
        ("G house 5, late brake", Human { brakes_when_loud: true, ..REALISTIC }, 4),
        ("H house 11, late brake", Human { brakes_when_loud: true, ..REALISTIC }, 10),
        ("I house 16, late brake", Human { brakes_when_loud: true, ..REALISTIC }, 15),
        ("J house 16, never brakes", Human { never_brakes: true, ..REALISTIC }, 15),
    ]
}

/// One line per player profile: the numbers a tuning change is judged by.
#[test]
#[ignore]
fn playtest_profiles() {
    let tag = std::env::var("PLAYTEST_TAG").unwrap_or_default();
    for (name, human, delivered) in profiles() {
        let name: &'static str = Box::leak(format!("{tag}{name}").into_boxed_str());
        report(&scenario(name, delivered, human, Oracle::default()));
    }
}
