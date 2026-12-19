//! The night as you play it: flying, landing, the chimney and the living
//! room. `sky` and `house` decide what happens; this screen reads the
//! controls and turns what happens into sound and speech.

use hearken::audio::Start;
use hearken::rumble::Effect;
use hearken::{
    Bus, ControllerAxis, Ctx, InputEvent, Key, Phase, Phases, Sound, State, TouchMode, Vec3,
};

use crate::house::{self, HouseEvent, Plan, Room, Walk};
use crate::rng::Rng;
use crate::run::{Delivery, Mode, Run};
use crate::sky::{self, Fly, Kind, Sky, SkyEvent};
use crate::{words, Act, ChristmasGame, Results};

/// A meter in the house is this many sound units, so a few steps across the
/// room is a clear change.
const ROOM_SCALE: f32 = 3.5;
/// The engine won't play anything above 1.0, so the sounds that swell (planes,
/// geese, the cat, the stairs) are recorded 5 dB hot and start out here.
pub(crate) const EASY: f32 = 0.56;
/// Meters from his edge where the purr starts swelling.
const CAT_HEARD: f64 = 3.0;
/// Seconds sliding down the chimney and climbing back up.
const DOWN_SECONDS: f64 = 1.3;
const UP_SECONDS: f64 = 1.1;
/// How far out the altitude pings start.
const PING_RANGE: f64 = sky::APPROACH;
/// A star on Christmas Eve stops the clock this long; in Endless it's points.
const STAR_SECONDS: f64 = 15.0;
const STAR_POINTS: u32 = 50;
/// A drone downed: time in Timed mode, points in Endless.
const DRONE_SECONDS: f64 = 5.0;
const DRONE_POINTS: u32 = 40;
/// Milk and cookies with your hearts full, in Timed mode.
const COOKIE_SECONDS: f64 = 5.0;
/// Face within this many degrees of a star and the height pings are its.
const STAR_LOCK: f64 = 25.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Flying,
    Down,
    Inside,
    Up,
    Over,
}

impl Phase for Stage {
    fn name(self) -> &'static str {
        match self {
            Stage::Flying => "flying",
            Stage::Down => "down",
            Stage::Inside => "inside",
            Stage::Up => "up",
            Stage::Over => "over",
        }
    }
}

struct FlightSounds {
    bells: Sound,
    wind: Sound,
    chimney: Sound,
    star: Sound,
    /// A delivery drone's whine, circling the roof.
    drone: Sound,
    hazards: Vec<(u32, Sound)>,
}

struct RoomSounds {
    bed: Sound,
    fire: Sound,
    tree: Sound,
    plate: Sound,
    purr: Sound,
    stairs: Sound,
    wrap: Sound,
}

impl Default for FlightSounds {
    fn default() -> Self {
        FlightSounds {
            bells: Sound::NONE,
            wind: Sound::NONE,
            chimney: Sound::NONE,
            star: Sound::NONE,
            drone: Sound::NONE,
            hazards: Vec::new(),
        }
    }
}

impl Default for RoomSounds {
    fn default() -> Self {
        let n = Sound::NONE;
        RoomSounds { bed: n, fire: n, tree: n, plate: n, purr: n, stairs: n, wrap: n }
    }
}

/// What a test can see of the screen each frame.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub stage: Option<Stage>,
    pub bearing: f64,
    pub distance: f64,
    pub above_roof: f64,
    pub me: (f64, f64),
    pub tree: (f64, f64),
    pub footsteps: bool,
    pub growling: bool,
    pub delivered: u32,
}

pub type Probe = std::rc::Rc<std::cell::RefCell<Snapshot>>;

pub struct Play {
    probe: Option<Probe>,
    pub run: Run,
    rng: Rng,
    pub sky: Sky,
    pub room: Option<Room>,
    stage: Phases<Stage>,
    timer: f64,
    soft: bool,
    flight: FlightSounds,
    rooms: RoomSounds,
    /// Where the room's loops seem to be, as directions that turn smoothly:
    /// fire, tree, plate, purr, stairs. None till placed.
    room_dirs: [Option<f64>; 5],
    ping_in: f64,
    star_ping_in: f64,
    low_in: f64,
    trees_in: f64,
    /// Your height last frame, to tell when you're going down.
    last_z: f64,
    /// Climb and dive wait for you to let go after takeoff: the Down you
    /// were holding to walk back to the fireplace isn't a dive.
    climb_latch: bool,
    /// How many yards and rooms have been explained; the first few get
    /// the full line.
    yards_told: u32,
    started: bool,
    /// Practice: which tips have been given, and their timers.
    tips: u32,
    tip_cd: f64,
    behind_for: f64,
    /// Santa's talk-down: seconds since he last said something, and what
    /// that was.
    talk_for: f64,
    /// Seconds close in without landing. Past a few, turning back just
    /// circles the roof, so it's straight on out and then turn.
    talk_near: f64,
    talk_last: String,
    lesson_timer: Option<(f64, Kind)>,
    /// Practice traffic: the plane's been, the geese still to come.
    traffic_on: bool,
    plane_passed: bool,
    geese_passed: bool,
    /// What just hit you in the traffic lesson: it comes round again.
    traffic_hit: Option<Kind>,
    /// Practice: the dog or the stairs to run again after a slip.
    retry_dog: bool,
    retry_steps: bool,
    star_passed: bool,
    drone_passed: bool,
    /// Practice's goodbye has been said.
    practice_done: bool,
    star_timer: Option<f64>,
    /// Practice: Santa's told you about Comet.
    heard_comet: bool,
    /// Real nights: the miss and circling tips.
    coach_cd: f64,
    turned: f64,
    last_bearing: f64,
    /// Keys still held from the sleigh don't walk you into the wall.
    walk_lock: bool,
    /// Where the listener is and faces, for sharpening the panning.
    ear: (Vec3, f32),
    /// Practice lessons waiting to be shown, and whether one's up now.
    lessons: Vec<String>,
    in_lesson: bool,
    /// What to do now, said the moment the lesson closes.
    after: Option<String>,
    /// The button that closed a lesson at the tree, still held this long:
    /// it's somebody setting the present down, so it counts.
    carry: Option<f64>,
    /// What's under the tree at this house, named when you're done.
    gifts: Vec<&'static str>,
    /// Presents given lately, so the same one doesn't come round twice a night.
    recent_presents: Vec<&'static str>,
    music_level: f32,
}

impl Play {
    pub fn new(mode: Mode) -> Play {
        Play::with_seed(mode, None)
    }

    pub fn with_seed(mode: Mode, seed: Option<u64>) -> Play {
        let mut rng = seed.map_or_else(Rng::from_time, Rng::new);
        let mut sky = Sky::new(&mut rng);
        sky.calm = mode == Mode::Practice;
        sky.stars_on = mode != Mode::Practice;
        sky.drones_on = mode != Mode::Practice;
        if mode == Mode::Practice {
            sky.geese_anger = 1.0;
        }
        if mode == Mode::Eve {
            // A five-minute night: most trips get a star.
            sky.star_chance = 0.7;
        }
        Play {
            probe: None,
            run: Run::new(mode),
            rng,
            sky,
            room: None,
            stage: Phases::new(Stage::Flying),
            timer: 0.0,
            soft: false,
            flight: FlightSounds::default(),
            rooms: RoomSounds::default(),
            room_dirs: [None; 5],
            ping_in: 0.0,
            star_ping_in: 0.0,
            low_in: 0.0,
            trees_in: 0.0,
            last_z: 0.0,
            climb_latch: false,
            yards_told: 0,
            started: false,
            tips: 0,
            tip_cd: 0.0,
            behind_for: 0.0,
            talk_for: 0.0,
            talk_near: 0.0,
            talk_last: String::new(),
            lesson_timer: None,
            traffic_on: false,
            plane_passed: false,
            geese_passed: false,
            traffic_hit: None,
            retry_dog: false,
            retry_steps: false,
            star_passed: false,
            drone_passed: false,
            practice_done: false,
            star_timer: None,
            heard_comet: false,
            coach_cd: 0.0,
            turned: 0.0,
            last_bearing: 0.0,
            walk_lock: false,
            ear: (Vec3::new(0.0, 0.0, 0.0), 0.0),
            lessons: Vec::new(),
            after: None,
            carry: None,
            in_lesson: false,
            gifts: Vec::new(),
            recent_presents: Vec::new(),
            music_level: 1.0,
        }
    }

    /// Reports what's happening into `probe` every frame, for tests.
    pub fn with_probe(mut self, probe: Probe) -> Play {
        self.probe = Some(probe);
        self.snapshot();
        self
    }

    /// Starts the night this many seconds in.
    pub fn starting_at(mut self, elapsed: f64) -> Play {
        self.run.elapsed = elapsed;
        self
    }

    fn snapshot(&self) {
        let Some(p) = &self.probe else { return };
        let s = &self.sky.sleigh;
        let mut snap = p.borrow_mut();
        snap.stage = Some(self.stage.get());
        snap.bearing = s.bearing_to(self.sky.house.x, self.sky.house.y);
        snap.distance = self.sky.distance_to_house();
        snap.above_roof = self.sky.above_roof();
        snap.delivered = self.run.delivered;
        if let Some(r) = &self.room {
            snap.me = (r.x, r.y);
            snap.tree = r.tree;
            snap.footsteps = r.footsteps_on();
            snap.growling = r.growling();
        }
    }

    fn family(&self) -> &'static str {
        words::FAMILIES[self.sky.house.family]
    }

    /// The stick, or the keys: x right, y up, each -1 to 1.
    fn stick(ctx: &Ctx<ChristmasGame>) -> (f64, f64) {
        let ax = ctx.controller.axis(ControllerAxis::LeftX);
        let ay = -ctx.controller.axis(ControllerAxis::LeftY);
        if ax.abs().max(ay.abs()) > STICK_REST {
            return (ax, ay);
        }
        let held = |a| if ctx.action_held(a) { 1.0 } else { 0.0 };
        (held(Act::Right) - held(Act::Left), held(Act::Up) - held(Act::Down))
    }

    /// Where the house is: "Hendersons, 140 meters at 2 o'clock, 20 meters
    /// above their roof."
    fn where_house(&self) -> String {
        let s = &self.sky.sleigh;
        let h = &self.sky.house;
        let d = self.sky.distance_to_house();
        let place = if d < sky::ROOF_RADIUS {
            "right over the chimney".to_string()
        } else {
            format!("{} {}", words::meters(d), words::oclock(s.bearing_to(h.x, h.y)))
        };
        let above = self.sky.above_roof();
        let height = if above >= 0.0 {
            format!("{} above their roof", words::meters(above))
        } else {
            format!("{} below their roof", words::meters(-above))
        };
        format!("The {}: {place}, {height}.", self.family())
    }

    fn fly_controls(&self, ctx: &Ctx<ChristmasGame>) -> String {
        let c = |a| crate::control_name(ctx, a);
        let line = format!(
            "{} and {} turn, {} climbs, {} dives. Hold {} to boost and {} to brake.",
            c(Act::Left),
            c(Act::Right),
            c(Act::Up),
            c(Act::Down),
            c(Act::Boost),
            c(Act::Brake)
        );
        words::cap(&line)
    }

    /// Practice explains everything; real nights keep the talk short.
    fn chatty(&self) -> bool {
        self.run.mode == Mode::Practice
    }

    fn next_house_line(&self) -> String {
        let s = &self.sky.sleigh;
        let h = &self.sky.house;
        let tail = if self.chatty() { " Head for the crackling chimney." } else { "" };
        format!(
            "Next: the {}, {} {}.{tail}",
            self.family(),
            words::meters(self.sky.distance_to_house()),
            words::oclock(s.bearing_to(h.x, h.y))
        )
    }

    // -- sound ---------------------------------------------------------------

    fn start_flight_sounds(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        self.flight.bells = ctx.audio.start_loop("sfx/bells", None, Bus::EFFECTS);
        self.flight.wind = ctx.audio.start_loop("amb/wind", None, Bus::AMBIENCE);
        let p = self.beacon_pos();
        self.flight.chimney = ctx.audio.start_loop("sfx/chimney", Some(self.at(p)), Bus::EFFECTS);
        self.ping_in = 0.0;
    }

    fn stop_flight_sounds(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        let f = std::mem::take(&mut self.flight);
        for s in [f.bells, f.wind, f.chimney, f.star, f.drone] {
            ctx.audio.stop(s, 300);
        }
        for (_, s) in f.hazards {
            ctx.audio.stop(s, 300);
        }
    }

    /// Where to put a sound so it pans sharper than it would: something a
    /// little off center sounds clearly off center.
    fn at(&self, p: Vec3) -> Vec3 {
        // Up close, things settle to the middle instead of flipping side to
        // side with every step: a meter and a bit in the house, a rooftop
        // in the sky.
        // With real 3D on, things go where they are in the sky; in the
        // house they still pan by how far across they are (glide).
        let real = crate::hrtf::HRTF_ACTIVE.load(std::sync::atomic::Ordering::Relaxed);
        match (self.stage.is(Stage::Flying), real) {
            // Flying, real 3D: things are exactly where they are.
            (true, true) => p,
            (true, false) => sharpen(self.ear.0, self.ear.1, p, 12.0),
            (false, _) => beside(self.ear.0, p, ROOM_PAN_SPAN * ROOM_SCALE as f64),
        }
    }

    /// A room loop's place, with real 3D on: its true distance, its
    /// direction by how far across it is (`beside`), turning there at a
    /// steady rate, so walking right past something sweeps it round you
    /// instead of snapping it there.
    fn glide(&mut self, i: usize, p: Vec3, dt: f64) -> Vec3 {
        if !crate::hrtf::HRTF_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) {
            return self.at(p);
        }
        let ear = self.ear.0;
        let q = beside(ear, p, ROOM_PAN_SPAN * ROOM_SCALE as f64);
        let (dx, dy) = ((q.x - ear.x) as f64, (q.y - ear.y) as f64);
        let dist = dx.hypot(dy);
        let truth = dx.atan2(dy);
        let dir = match self.room_dirs[i] {
            None => truth,
            // Right on top of it: keep the way it was, there's no way to go.
            Some(was) if dist < ROOM_ON_TOP * ROOM_SCALE as f64 => was,
            Some(was) => {
                let turn = sky::wrap_radians(truth - was);
                let most = ROOM_TURN.to_radians() * dt;
                was + (turn * (1.0 - (-dt / ROOM_TURN_EASE).exp())).clamp(-most, most)
            }
        };
        self.room_dirs[i] = Some(dir);
        let d = dist.max(ROOM_ON_TOP * ROOM_SCALE as f64);
        Vec3::new(ear.x + (dir.sin() * d) as f32, ear.y + (dir.cos() * d) as f32, p.z)
    }

    fn place_room_sounds(&mut self, ctx: &mut Ctx<ChristmasGame>, dt: f64) {
        let Some(room) = &self.room else { return };
        let (tree, cookies, cat, edge, stalking, coming) =
            (room.tree, room.cookies, room.cat_pos(), room.cat_edge(), room.cat_stalking(), room.coming());
        let me = (room.x, room.y);
        let fire_at = self.glide(0, Self::room_pos(house::FIREPLACE), dt);
        let tree_at = self.glide(1, Self::room_pos(tree), dt);
        let plate_at = cookies.map(|c| self.glide(2, Self::room_pos(c), dt));
        let purr_at = cat.map(|c| self.glide(3, Self::room_pos(c), dt));
        let stairs_at = self.glide(4, Self::room_pos(house::STAIRS), dt);
        let r = &self.rooms;
        ctx.audio.set_position(r.fire, Some(fire_at));
        ctx.audio.set_volume(r.fire, behind_dim(me, house::FIREPLACE));
        ctx.audio.set_position(r.tree, Some(tree_at));
        ctx.audio.set_volume(r.tree, behind_dim(me, tree));
        if let (Some(c), Some(at)) = (cookies, plate_at) {
            ctx.audio.set_position(r.plate, Some(at));
            ctx.audio.set_volume(r.plate, behind_dim(me, c));
        }
        if let (Some(c), Some(at)) = (cat, purr_at) {
            ctx.audio.set_position(r.purr, Some(at));
            ctx.audio.set_volume(r.purr, purr_volume(edge.unwrap_or(9.0), stalking) * behind_dim(me, c));
        }
        ctx.audio.set_position(r.stairs, Some(stairs_at));
        // They get louder all the way down.
        if let Some(p) = coming {
            ctx.audio.set_volume(r.stairs, stairs_volume(p));
        }
    }

    fn room_pos(p: (f64, f64)) -> Vec3 {
        Vec3::new(p.0 as f32 * ROOM_SCALE, p.1 as f32 * ROOM_SCALE, 0.0)
    }

    fn start_room_sounds(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        let Some(room) = &self.room else { return };
        self.room_dirs = [None; 5];
        let ear = (Self::room_pos((room.x, room.y)), 0.0);
        ctx.audio.set_listener(ear.0, ear.1);
        self.ear = ear;
        let r = &mut self.rooms;
        r.bed = ctx.audio.start_loop("amb/room", None, Bus::AMBIENCE);
        r.fire = ctx
            .audio
            .start_loop("sfx/fire", Some(Self::room_pos(house::FIREPLACE)), Bus::EFFECTS);
        r.tree = ctx
            .audio
            .start_loop("sfx/tree", Some(Self::room_pos(room.tree)), Bus::EFFECTS);
        if let Some(c) = room.cookies {
            r.plate = ctx.audio.start_loop("sfx/plate", Some(Self::room_pos(c)), Bus::EFFECTS);
        }
        if let Some(c) = room.cat {
            r.purr = ctx.audio.start_at_with("sfx/purr", Some(Self::room_pos(c)), Bus::EFFECTS, Start::LOOP.volume(EASY));
        }
    }

    fn stop_room_sounds(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        let r = std::mem::take(&mut self.rooms);
        for s in [r.bed, r.fire, r.tree, r.plate, r.purr, r.stairs, r.wrap] {
            ctx.audio.stop(s, 250);
        }
    }

    /// The chimney beacon: toward the house, never so far it fades out.
    fn beacon_pos(&self) -> Vec3 {
        let s = &self.sky.sleigh;
        let h = &self.sky.house;
        let d = self.sky.distance_to_house().max(0.01);
        let k = d.min(25.0) / d;
        Vec3::new(
            (s.x + (h.x - s.x) * k) as f32,
            (s.y + (h.y - s.y) * k) as f32,
            s.z as f32,
        )
    }

    /// The flight tune, lowered while a hazard is near and in the house.
    fn set_music_level(&mut self, ctx: &mut Ctx<ChristmasGame>, level: f32) {
        if self.music_level == level {
            return;
        }
        self.music_level = level;
        if let Some(m) = ctx.audio.music_sound() {
            ctx.audio.set_volume_over(m, level, 500);
        }
    }

    fn update_flight_sound(&mut self, ctx: &mut Ctx<ChristmasGame>, dt: f64) {
        let s = self.sky.sleigh.clone();
        let danger = self
            .sky
            .hazards
            .iter()
            .any(|h| s.distance_to(h.x, h.y) < 160.0);
        let near_house = self.sky.distance_to_house() < sky::YARD;
        self.set_music_level(ctx, if danger { 0.3 } else if near_house { 0.6 } else { 1.0 });
        self.ear = (Vec3::new(s.x as f32, s.y as f32, s.z as f32), s.heading as f32);
        ctx.audio.set_listener(self.ear.0, self.ear.1);
        let pace = (s.speed / sky::BOOST) as f32;
        // Faster is higher, and a streak brightens them, up to three semitones.
        let lift = (self.run.multiplier() - 1.0) / (crate::run::STREAK_MAX - 1.0);
        ctx.audio.set_pitch(self.flight.bells, (0.8 + pace * 0.4) * 2f32.powf(lift as f32 * 3.0 / 12.0));
        ctx.audio.set_volume(self.flight.bells, 0.55);
        ctx.audio.set_volume(self.flight.wind, 0.3 + pace * 0.4);
        let d = self.sky.distance_to_house();
        // A drone whines round the roof, heard once you're on your way in.
        let drone = self.sky.drone_at().filter(|_| d < 160.0);
        match (drone, self.flight.drone == Sound::NONE) {
            (Some((x, y, z)), fresh) => {
                let p = self.at(Vec3::new(x as f32, y as f32, z as f32));
                if fresh {
                    self.flight.drone = ctx.audio.start_loop("sfx/drone", Some(p), Bus::EFFECTS);
                    ctx.audio.set_volume(self.flight.drone, DRONE_VOLUME);
                }
                ctx.audio.set_position(self.flight.drone, Some(p));
            }
            (None, false) => {
                ctx.audio.stop(self.flight.drone, 300);
                self.flight.drone = Sound::NONE;
            }
            (None, true) => {}
        }
        ctx.audio.set_position(self.flight.chimney, Some(self.at(self.beacon_pos())));
        ctx.audio
            .set_volume(self.flight.chimney, (0.6 + 0.4 * (1.0 - d / 300.0)).clamp(0.6, 1.0) as f32);
        for (id, snd) in &self.flight.hazards {
            if let Some(h) = self.sky.hazards.iter().find(|h| h.id == *id) {
                ctx.audio
                    .set_position(*snd, Some(self.at(Vec3::new(h.x as f32, h.y as f32, h.z as f32))));
                ctx.audio.set_volume(*snd, traffic_volume(s.distance_to(h.x, h.y)));
            }
        }
        // Whatever you're facing gets the height pings: turn toward a star
        // and they lock onto it, turn back to the house and they're the
        // roof's again.
        let mut star_lock = false;
        if let Some(st) = self.sky.star.clone() {
            let p = self.at(Vec3::new(st.x as f32, st.y as f32, st.z as f32));
            ctx.audio.set_position(self.flight.star, Some(p));
            let sb = s.bearing_to(st.x, st.y).abs();
            star_lock = sb < STAR_LOCK;
            if star_lock {
                self.star_ping_in -= dt;
                if self.star_ping_in <= 0.0 {
                    let far = s.distance_to(st.x, st.y);
                    self.star_ping_in = (far / 150.0 * 0.7).clamp(0.2, 0.6);
                    let dz = s.z - st.z;
                    if dz.abs() < sky::STAR_HEIGHT {
                        ctx.audio.play("sfx/alt_good", Bus::EFFECTS);
                    } else {
                        // Steeper than a roof's: a star is a small target.
                        let ping = ctx.audio.play("sfx/alt", Bus::EFFECTS);
                        ctx.audio.set_pitch(ping, (2f64.powf(dz / 12.0)).clamp(0.4, 2.8) as f32);
                    }
                }
            } else {
                self.star_ping_in = 0.0;
            }
        }

        // Pings for the roof's height, faster as you close in: higher
        // pitched the higher you are, a chime when you're low enough.
        if d < PING_RANGE && !star_lock {
            self.ping_in -= dt;
            if self.ping_in <= 0.0 {
                self.ping_in = (d / PING_RANGE * 0.7).max(0.18);
                let above = self.sky.above_roof();
                if (0.0..=sky::LAND_WINDOW).contains(&above) {
                    ctx.audio.play("sfx/alt_good", Bus::EFFECTS);
                } else {
                    let p = ctx.audio.play("sfx/alt", Bus::EFFECTS);
                    ctx.audio
                        .set_pitch(p, (2f64.powf(above / 25.0)).clamp(0.4, 2.8) as f32);
                }
            }
        }
        // Low over the trees and still going down: the branches, always the
        // same. Level off or climb and they stop.
        let sinking = self.last_z - s.z > 0.5 * dt;
        self.last_z = s.z;
        self.trees_in = (self.trees_in - dt).max(0.0);
        if sinking && self.trees_in <= 0.0 && self.sky.near_trees() {
            self.trees_in = TREES_GAP;
            ctx.audio.play("sfx/trees", Bus::EFFECTS);
        }
        // In the yard, down below the roof beside it.
        if d <= sky::YARD && d > self.sky.roof_radius && s.z < self.sky.house.roof - 0.5 {
            self.low_in -= dt;
            if self.low_in <= 0.0 {
                self.low_in = 0.6;
                ctx.audio.play("sfx/low", Bus::EFFECTS);
            }
        }
    }

    // -- what happens --------------------------------------------------------

    /// A heart gone, said with what took it. Ends the night on the last.
    fn lose_heart(&mut self, ctx: &mut Ctx<ChristmasGame>, why: &str) {
        if self.run.mode == Mode::Practice {
            ctx.rumble(Effect::bump(0.4));
        } else {
            ctx.audio.play("sfx/heart_lost", Bus::EFFECTS);
            ctx.rumble(Effect::thump(0.9));
        }
        let last = self.run.lose_heart();
        if last {
            ctx.say(format!("{why} And that was your last heart."));
            self.end(ctx, true);
        } else if self.run.mode == Mode::Practice {
            ctx.say(format!("{why} I ran out of usage before I had Clause Bot code in the hearts simulation. Lucky you!"));
        } else {
            ctx.say(format!("{why} {} left.", words::hearts(self.run.hearts)));
        }
    }

    fn on_sky(&mut self, ctx: &mut Ctx<ChristmasGame>, e: SkyEvent) {
        let s = self.sky.sleigh.clone();
        match e {
            SkyEvent::Spawned { id, kind } => {
                let Some(h) = self.sky.hazards.iter().find(|h| h.id == id) else { return };
                let p = Vec3::new(h.x as f32, h.y as f32, h.z as f32);
                let (key, line) = match kind {
                    Kind::Plane => (
                        "sfx/plane",
                        {
                            let dz = h.z - s.z;
                            let what = if dz > 6.0 {
                                "above you. Stay low!"
                            } else if dz < -6.0 {
                                "below you. Stay high!"
                            } else {
                                "right at your height. Climb or dive!"
                            };
                            format!("Plane {}, {what}", words::side(s.bearing_to(h.x, h.y)))
                        },
                    ),
                    Kind::Geese => (
                        "sfx/geese",
                        "Geese ahead! Climb over them or turn away.".to_string(),
                    ),
                };
                let snd = ctx.audio.start_at_with(key, Some(self.at(p)), Bus::EFFECTS, Start::LOOP.volume(EASY));
                self.flight.hazards.push((id, snd));
                ctx.say(line);
            }
            SkyEvent::Gone { id } => {
                if self.traffic_on && !self.geese_passed && self.lesson_timer.is_none() && self.sky.hazards.is_empty() {
                    self.next_traffic();
                }
                if let Some(i) = self.flight.hazards.iter().position(|(h, _)| *h == id) {
                    let (_, snd) = self.flight.hazards.remove(i);
                    ctx.audio.stop(snd, 600);
                }
            }
            SkyEvent::NearMiss { id, .. } => {
                if let Some(h) = self.sky.hazards.iter().find(|h| h.id == id) {
                    let p = Vec3::new(h.x as f32, h.y as f32, h.z as f32);
                    ctx.audio.play_at("sfx/whoosh", self.at(p), Bus::EFFECTS);
                }
            }
            SkyEvent::Hit { kind, .. } => {
                ctx.audio.play("sfx/hit", Bus::EFFECTS);
                let why = match kind {
                    Kind::Plane => "Clipped by a plane! Somewhere, a pilot is filing a very confusing report.",
                    Kind::Geese => "Right through the geese! They spin you right round, and you'll be picking feathers out of the sleigh till New Year's.",
                };
                self.lose_heart(ctx, why);
                if self.run.mode == Mode::Practice && self.traffic_on {
                    self.traffic_hit = Some(kind);
                }
            }
            SkyEvent::Treetops => {
                ctx.audio.play("sfx/treetops", Bus::EFFECTS);
                self.lose_heart(ctx, "Into the treetops! Comet yanks you back out, and he is not happy about it.");
            }
            SkyEvent::Crash => {
                ctx.audio.play("sfx/crash", Bus::EFFECTS);
                let why = format!("Bonk! Right into the side of the {}' house. Come in a little higher.", self.family());
                self.lose_heart(ctx, &why);
            }
            SkyEvent::Bounce => {
                ctx.audio.play("sfx/bounce", Bus::EFFECTS);
                ctx.rumble(Effect::bump(0.6));
                let brake = crate::control_name(ctx, Act::Brake);
                ctx.say(format!("Too fast! You bounced right off the roof. Hold {brake} the whole way in, and don't let go till you're down."));
            }
            SkyEvent::Gust { from_left } => {
                let (rx, ry) = s.right();
                let side = if from_left { -1.0 } else { 1.0 };
                let p = Vec3::new(
                    (s.x + rx * side * 15.0) as f32,
                    (s.y + ry * side * 15.0) as f32,
                    s.z as f32,
                );
                ctx.audio.play_at("sfx/gust", self.at(p), Bus::EFFECTS);
                ctx.say_queued(if from_left { "Gust from the left!" } else { "Gust from the right!" });
            }
            SkyEvent::Missed(miss) => self.missed(ctx, miss),
            SkyEvent::EnterYard => {
                ctx.audio.play("sfx/yard", Bus::EFFECTS);
                self.yards_told += 1;
                if self.run.mode == Mode::Practice && self.run.delivered == 0 {
                    return;
                }
                let line = if self.yards_told <= 2 && self.chatty() {
                    format!(
                        "Over the {}' yard. Hold {} the whole way in, and drop toward the roof. Once the pings turn into a chime, you're low enough, so fly over the chimney.",
                        self.family(),
                        crate::control_name(ctx, Act::Brake)
                    )
                } else {
                    // The first couple of houses, and after a rough landing,
                    // a reminder for anyone not braking yet.
                    let braking = ctx.action_held(Act::Brake);
                    let remind = self.run.mode != Mode::Practice && !braking && (self.run.delivered < 2 || !self.soft);
                    if remind {
                        format!("The {}' yard. Hold {} till you land.", self.family(), crate::control_name(ctx, Act::Brake))
                    } else {
                        format!("The {}' yard.", self.family())
                    }
                };
                let line = if self.sky.drone.is_some() { format!("{line} Drone!") } else { line };
                ctx.say_queued(line);
            }
            SkyEvent::Chasing { .. } => {
                ctx.say(if self.chatty() {
                    "The geese turned around! Boost to outrun them. If you don't, they'll follow you to the next house, and wait on the roof for you."
                } else {
                    "The geese turned around! Boost!"
                });
            }
            SkyEvent::DroneHit => {
                ctx.audio.play("sfx/hit", Bus::EFFECTS);
                ctx.rumble(Effect::bump(0.6));
                let act = crate::control_name(ctx, Act::Action);
                let why = if self.run.mode == Mode::Practice {
                    format!("Thwack! Turn toward the whine, and when it's right in front of you, press {act}.")
                } else {
                    "Thwack! A delivery drone clips the sleigh. Somebody's air fryer is going to be late.".to_string()
                };
                self.lose_heart(ctx, &why);
            }
            SkyEvent::Shook { .. } => {
                ctx.say("You lost the geese!");
            }
            SkyEvent::StarSpawned => {
                let Some(st) = self.sky.star.clone() else { return };
                let p = self.at(Vec3::new(st.x as f32, st.y as f32, st.z as f32));
                self.flight.star = ctx.audio.start_loop("sfx/star", Some(p), Bus::EFFECTS);
                // The blink blink is the alert; the twinkle and its pings
                // lead you in. No words, so nothing gets talked over.
                ctx.audio.play_at("sfx/star_appear", p, Bus::EFFECTS);
                self.star_ping_in = 0.6;
            }
            SkyEvent::StarGot => {
                ctx.audio.stop(self.flight.star, 100);
                self.flight.star = Sound::NONE;
                ctx.audio.play("sfx/star_get", Bus::EFFECTS);
                match self.run.mode {
                    Mode::Eve => {
                        self.run.hold += STAR_SECONDS;
                        ctx.say(format!("Star! {} more seconds on the clock.", STAR_SECONDS as u32));
                    }
                    Mode::Endless => {
                        self.run.score += STAR_POINTS;
                        ctx.say(format!("Star! {STAR_POINTS} points."));
                    }
                    Mode::Practice => {
                        self.star_passed = true;
                        teach(&mut self.lessons, "Got it! In Timed mode, a star puts 15 seconds back on the clock, and in Endless it's worth points. Land at the next house. One more thing after that, and then you're done.");
                    }
                }
            }
            SkyEvent::StarGone => {
                ctx.audio.stop(self.flight.star, 1500);
                self.flight.star = Sound::NONE;
                if self.run.mode == Mode::Practice && !self.star_passed {
                    teach(&mut self.lessons, "That one fizzled out. Here's another. Turn till the twinkle's in front of you, then climb or dive till the pings chime.");
                    self.star_timer = Some(2.0);
                }
            }
            SkyEvent::Landed { soft } => {
                ctx.audio.play("sfx/land", Bus::EFFECTS);
                ctx.rumble(Effect::bump(0.4));
                self.soft = soft;
                self.sky.star = None;
                self.stop_flight_sounds(ctx);
                // A sparkle for a soft one, a clunk for a thud.
                ctx.audio.play(if soft { "sfx/soft_land" } else { "sfx/thud" }, Bus::EFFECTS);
                if self.chatty() {
                    ctx.say(if soft {
                        "Soft landing! Hear that sparkle? That's bonus points.".to_string()
                    } else {
                        let brake = crate::control_name(ctx, Act::Brake);
                        format!("Landed. Kind of a thud, but it counts. Next time, hold {brake} the whole way down and you'll get the sparkle.")
                    });
                }
                if self.stage.set(ctx, Stage::Down) {
                    self.timer = DOWN_SECONDS;
                    ctx.audio.play("sfx/down", Bus::EFFECTS);
                }
            }
        }
    }

    fn go_inside(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        self.set_music_level(ctx, 0.25);
        let diff = self.run.difficulty();
        let room = if self.run.mode == Mode::Practice {
            let plan = self.practice_plan();
            let mut r = Room::with_plan(&mut self.rng, plan);
            // One house teaches the grown-up on the stairs, the next one the
            // kid. After the lessons it could be either.
            match self.run.delivered {
                2 => r.grown_up(),
                3 => r.kid_wakes(),
                _ => {}
            }
            r
        } else {
            Room::new(&mut self.rng, diff)
        };
        let mut room = room;
        let all = words::PRESENTS;
        let mut i = all.iter().position(|p| *p == room.present).unwrap_or(0);
        self.gifts.clear();
        for _ in 0..room.presents {
            // Fresh ones, and only one with a comment per house.
            let has_aside = self.gifts.iter().any(|g| words::present_aside(g).is_some());
            for _ in 0..all.len() {
                let taken = self.gifts.contains(&all[i]);
                let aside = has_aside && words::present_aside(all[i]).is_some();
                if !self.recent_presents.contains(&all[i]) && !taken && !aside {
                    break;
                }
                i = (i + 1) % all.len();
            }
            self.gifts.push(all[i]);
            self.recent_presents.push(all[i]);
            if self.recent_presents.len() > all.len() / 2 {
                self.recent_presents.remove(0);
            }
        }
        // The one with a comment goes last, so the comment follows it.
        self.gifts.sort_by_key(|g| words::present_aside(g).is_some());
        room.present = self.gifts[0];
        let presents = room.presents;
        self.room = Some(room);
        self.stage.set(ctx, Stage::Inside);
        self.start_room_sounds(ctx);
        self.walk_lock = true;
        if let Some(line) = self.practice_room_line(ctx) {
            if let Some(room) = &mut self.room {
                room.hold_off(2.0);
            }
            teach(&mut self.lessons, line);
            if self.run.delivered == 0 {
                self.after = Some("Okay, go find that tree.".into());
            }
            return;
        }
        let count = if presents > 1 {
            format!(" This house gets {presents} presents.")
        } else {
            String::new()
        };
        ctx.say(format!("The {}' living room.{count}", self.family()));
        // Santa's texts come here, where nothing in the sky can talk over
        // them, and the house waits for him to finish.
        if let Some(text) = self.run.text_due() {
            ctx.audio.play("sfx/text", Bus::UI);
            ctx.say_queued(text);
            if let Some(room) = &mut self.room {
                room.hold_off(1.0 + text.len() as f64 / 20.0);
            }
        }
    }

    fn on_room(&mut self, ctx: &mut Ctx<ChristmasGame>, e: HouseEvent) {
        let Some(room) = &self.room else { return };
        let act = crate::control_name(ctx, Act::Action);
        match e {
            HouseEvent::Step => {
                ctx.audio.play("sfx/step", Bus::EFFECTS);
            }
            HouseEvent::Wall => {
                ctx.audio.play("sfx/wall", Bus::EFFECTS);
            }
            HouseEvent::AtTree => {
                // The jingle every time, so practice teaches what it means.
                ctx.audio.play("sfx/at_tree", Bus::EFFECTS);
                let lesson = self.run.mode == Mode::Practice && self.run.delivered == 0;
                let line = if lesson {
                    teach(&mut self.lessons, "Hear that jingle? You made it to the tree. Anything you reach in a house jingles like that. As soon as I'm done talking, you get to set the present down. Because you're taking my place this year, you'll also know what each present is. For better or worse. Ho ho hooo!");
                    self.after = Some(format!("Okay, now hold {act}, and don't let go till you hear the present land."));
                    return;
                } else if !self.chatty() {
                    return;
                } else if room.left > 1 {
                    format!("At the tree. Hold {act} to set your {} presents down.", room.left)
                } else {
                    format!("At the tree. Hold {act} to set the present down.")
                };
                ctx.say(line);
            }
            HouseEvent::PlacingStart => {
                // In your hands, so dead center.
                self.rooms.wrap = ctx.audio.start_loop("sfx/wrap", None, Bus::EFFECTS);
            }
            HouseEvent::PlacingStopped => {
                ctx.audio.stop(self.rooms.wrap, 150);
                self.rooms.wrap = Sound::NONE;
            }
            HouseEvent::AtCookies => {
                // Inside, everything you reach gets the tree's jingle.
                ctx.audio.play("sfx/at_tree", Bus::EFFECTS);
                if self.chatty() {
                    ctx.say(format!("Milk and cookies! That jingle means you're right at the plate. {} to dig in.", words::cap(&act)));
                }
            }
            HouseEvent::AtFireplace => {
                ctx.audio.play("sfx/at_tree", Bus::EFFECTS);
                if self.chatty() {
                    ctx.say(format!("Back at the fireplace. That jingle means you're there. {} to climb out.", words::cap(&act)));
                }
            }
            HouseEvent::Placed { left } => {
                ctx.audio.play("sfx/present", Bus::EFFECTS);
                if left > 0 {
                    if self.chatty() {
                        ctx.say(format!("One down, {left} to go. Keep holding."));
                    }
                } else {
                    ctx.audio.stop(self.rooms.wrap, 150);
                    self.rooms.wrap = Sound::NONE;
                    ctx.audio.stop(self.rooms.tree, 800);
                    self.rooms.tree = Sound::NONE;
                    let mut what = words::and_list(&self.gifts);
                    let aside = self.gifts.iter().find_map(|g| words::present_aside(g));
                    // The first house gets talked back to the fireplace right
                    // away, later ones only if it's taking a while.
                    self.talk_last.clear();
                    self.talk_for = if self.run.delivered == 0 { TALK_NEW } else { -8.0 };
                    let down = crate::control_name(ctx, Act::Down);
                    if self.run.mode == Mode::Practice && self.run.delivered == 0 {
                        teach(&mut self.lessons, format!(
                            "Perfect. You leave {what} under the tree.{} Now for the crackling fireplace. It's behind you, and you don't turn around in a house, you just walk backwards. Hold {down} till you hear the jingle, then press {act} to climb out.",
                            aside.map(|a| format!(" {a}")).unwrap_or_default()
                        ));
                    } else if self.chatty() {
                        ctx.say(format!(
                            "You leave {what} under the tree.{} Now head back to the crackling fireplace.",
                            aside.map(|a| format!(" {a}")).unwrap_or_default()
                        ));
                    } else {
                        if let Some(a) = aside {
                            what = format!("{what}. {a}");
                        } else {
                            what.push('.');
                        }
                        ctx.say(format!("You leave {what}"));
                    }
                }
            }
            HouseEvent::Ate => {
                ctx.audio.play("sfx/munch", Bus::EFFECTS);
                ctx.audio.stop(self.rooms.plate, 200);
                self.rooms.plate = Sound::NONE;
                let line = words::COOKIE_LINES[self.rng.below(words::COOKIE_LINES.len())]
                    .replace("{family}", &format!("the {}", self.family()));
                if self.run.cookies() {
                    ctx.audio.play("sfx/heart_gain", Bus::EFFECTS);
                    ctx.say(format!("{line} You get a heart back. That's {}.", words::hearts(self.run.hearts)));
                } else {
                    if self.run.mode == Mode::Practice {
                        ctx.say(format!("{line} On a real night, that wins you a heart back."));
                    } else if self.run.mode == Mode::Eve {
                        // Timed mode: full hearts buy you time instead.
                        self.run.hold += COOKIE_SECONDS;
                        ctx.say(format!("{line} Your hearts are full, so that's {} more seconds on the clock.", COOKIE_SECONDS as u32));
                    } else {
                        ctx.say(format!("{line} Your hearts are full, so take {} points instead.", crate::run::COOKIE_POINTS));
                    }
                }
            }
            HouseEvent::Almost { steps, clock } => {
                let steps = if steps == 1 { "1 step".to_string() } else { format!("{steps} steps") };
                let way = words::oclock(clock as f64 * 30.0);
                ctx.say(format!("Almost. The tree's {steps} away, {way}."));
            }
            HouseEvent::CatMoves => {
                if let Some(c) = room.cat_pos() {
                    ctx.audio.start_at_with("sfx/mrrp", Some(self.at(Self::room_pos(c))), Bus::EFFECTS, Start::ONCE.volume(EASY));
                }
            }
            HouseEvent::CatClose => {
                // The purr jumps up as you get close.
                if let Some(c) = room.cat_pos() {
                    ctx.audio.play_at("sfx/hiss", self.at(Self::room_pos(c)), Bus::EFFECTS);
                }
                if self.chatty() {
                    ctx.say("Hear that hiss? You're walking right at the cat. Go around.");
                }
            }
            HouseEvent::NothingHere => {
                let way = self.way_to_fire().map(|(_, line)| format!(" Fireplace: {line}")).unwrap_or_default();
                ctx.say(format!("Nothing here to grab.{way}"));
            }
            HouseEvent::StillHavePresent => ctx.say("You've still got the present! Tree first, then the fireplace."),
            HouseEvent::Leave => {
                self.stop_room_sounds(ctx);
                ctx.audio.play("sfx/up", Bus::EFFECTS);
                if self.stage.set(ctx, Stage::Up) {
                    self.timer = UP_SECONDS;
                }
            }
            HouseEvent::CatYowl => {
                ctx.audio.play("sfx/yowl", Bus::EFFECTS);
                ctx.audio.stop(self.rooms.purr, 100);
                self.rooms.purr = Sound::NONE;
                self.lose_heart(ctx, "You stepped on the cat! He's going to remember this. Cats always do.");
                if self.run.mode == Mode::Practice {
                    teach(&mut self.lessons, "Listen for the purr before you walk, and if it's in front of you, go around. That little trill means he's getting up. If you step on him or he gets you, that's a heart gone!");
                }
            }
            HouseEvent::CatStalks => {
                if let Some(c) = room.cat_pos() {
                    ctx.audio.start_at_with("sfx/mrrp", Some(self.at(Self::room_pos(c))), Bus::EFFECTS, Start::ONCE.volume(EASY));
                }
                ctx.say(if self.chatty() { "Here comes the cat! Walk away from him. You're faster. When his trill goes low and cross, he's about to pounce, so step away quick." } else { "Cat's coming!" });
            }
            HouseEvent::CatCrouch => {
                // A low, cross mrrp right where it is: move!
                if let Some(c) = room.cat_pos() {
                    let cross = Start::ONCE.pitch(POUNCE_PITCH).volume(POUNCE_VOLUME);
                    ctx.audio.start_at_with("sfx/mrrp", Some(self.at(Self::room_pos(c))), Bus::EFFECTS, cross);
                }
            }
            HouseEvent::CatGaveUp => {
                if let Some(c) = room.cat_pos() {
                    ctx.audio.start_at_with("sfx/mrrp", Some(self.at(Self::room_pos(c))), Bus::EFFECTS, Start::ONCE.volume(EASY));
                }
                if self.chatty() {
                    ctx.say("He's lost interest. For now.");
                }
            }
            HouseEvent::CatMissed => {
                if self.chatty() {
                    ctx.say("Missed you! He gives up.");
                }
            }
            HouseEvent::CatSwat => {
                ctx.audio.play("sfx/yowl", Bus::EFFECTS);
                self.lose_heart(ctx, "The cat got you! Right on the ankle.");
                if self.run.mode == Mode::Practice {
                    teach(&mut self.lessons, "He got you. When you hear that trill and the purr starts coming closer, walk away. You're faster than he is. Lead him off, then double back to the tree.");
                }
            }
            HouseEvent::DogGrowl => {
                if let Some(d) = &room.dog {
                    ctx.audio.play_at("sfx/growl", self.at(Self::room_pos((d.x, d.y))), Bus::EFFECTS);
                }
                if self.chatty() {
                    ctx.say(format!("Dog's growling! {}, quick, toss it a treat!", words::cap(&act)));
                } else {
                    ctx.say("Dog's growling!");
                }
            }
            HouseEvent::DogBark => {
                if let Some(d) = &room.dog {
                    ctx.audio.play_at("sfx/bark", self.at(Self::room_pos((d.x, d.y))), Bus::EFFECTS);
                }
                self.lose_heart(ctx, "Woof woof! The dog's barking, and the lights are coming on upstairs.");
                if self.run.mode == Mode::Practice {
                    self.retry_dog = true;
                    teach(&mut self.lessons, format!("Too slow with the treat. It'll growl again in a sec, and the second you hear it, press {act}."));
                }
            }
            HouseEvent::DogFed => {
                if let Some(d) = &room.dog {
                    ctx.audio.play_at("sfx/treat", self.at(Self::room_pos((d.x, d.y))), Bus::EFFECTS);
                }
                ctx.say("Crunch crunch. The tail starts thumping. Who's a good dog?");
            }
            HouseEvent::StepsStart { kid } => {
                let p = self.at(Self::room_pos(house::STAIRS));
                self.rooms.stairs = ctx.audio.start_at_with("sfx/stairs", Some(p), Bus::EFFECTS, Start::LOOP.volume(if kid { EASY } else { stairs_volume(0.0) }));
                if kid {
                    ctx.audio.play_at("sfx/kid", p, Bus::EFFECTS);
                    ctx.say("Freeze! \"Mom? Is that Santa?\"");
                } else {
                    ctx.say(if self.chatty() {
                        "Someone's coming downstairs! Finish up and get out, or hide in a corner and don't move."
                    } else {
                        "Someone's coming!"
                    });
                }
            }
            HouseEvent::InCorner => {
                // The tree's jingle, like everything else you reach inside.
                ctx.audio.play("sfx/at_tree", Bus::EFFECTS);
                if self.chatty() {
                    ctx.say("You're in the corner. Now don't move.");
                }
            }
            HouseEvent::LookingAround => {
                ctx.audio.stop(self.rooms.stairs, 400);
                self.rooms.stairs = Sound::NONE;
                ctx.say(if self.chatty() { "They're in the room. Don't move a muscle." } else { "Don't move." });
            }
            HouseEvent::StepsGone => {
                ctx.audio.stop(self.rooms.stairs, 600);
                self.rooms.stairs = Sound::NONE;
                ctx.say("Okay, they went back to bed. You're good.");
            }
            HouseEvent::Caught { kid } => {
                ctx.audio.stop(self.rooms.stairs, 300);
                self.rooms.stairs = Sound::NONE;
                let why = if kid {
                    "Busted! \"Wait. You're not Santa.\""
                } else {
                    "Busted! A sleepy dad in a bathrobe is just staring at you. You wave. He waves back. Super awkward."
                };
                self.lose_heart(ctx, why);
                if self.run.mode == Mode::Practice {
                    self.retry_steps = true;
                    let tip = if kid {
                        "You moved while the kid was up. One more try. As soon as you hear them, let go of everything and stay put till they've gone back to bed."
                    } else {
                        "They caught you out in the open. One more try. When you hear them coming, either finish up and get up the chimney, or get into a corner. The corner jingles when you're in it. Then don't move till they go back up."
                    };
                    teach(&mut self.lessons, tip);
                }
            }
        }
    }

    /// Back up the chimney: score the house, pick the next one, fly.
    fn take_off(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        self.climb_latch = true;
        let clean = self.room.as_ref().is_some_and(|r| r.clean);
        let presents = self.room.as_ref().map_or(1, |r| r.presents);
        self.room = None;
        let d = Delivery {
            presents,
            soft_landing: self.soft,
            clean_house: clean,
            flight_seconds: self.sky.flight_time,
        };
        self.run.deliver(&d);
        self.sky.take_off(&mut self.rng, self.run.delivered);
        self.stage.set(ctx, Stage::Flying);
        ctx.audio.play("sfx/takeoff", Bus::EFFECTS);
        let score = ctx.audio.play("sfx/score", Bus::UI);
        // Higher the longer your streak.
        let lift = (self.run.multiplier() - 1.0) / (crate::run::STREAK_MAX - 1.0);
        ctx.audio.set_pitch(score, 2f32.powf(lift as f32 * 5.0 / 12.0));
        self.start_flight_sounds(ctx);
        // A flock that chased you here was waiting on the roof.
        let waiting = self.sky.chasers();
        for id in &waiting {
            if let Some(h) = self.sky.hazards.iter().find(|h| h.id == *id) {
                let p = Vec3::new(h.x as f32, h.y as f32, h.z as f32);
                let snd = ctx.audio.start_at_with("sfx/geese", Some(self.at(p)), Bus::EFFECTS, Start::LOOP.volume(EASY));
                self.flight.hazards.push((*id, snd));
            }
        }
        self.turned = 0.0;
        if self.run.mode == Mode::Practice {
            let delivered = format!("Delivered! {}", self.next_house_line());
            self.practice_takeoff(ctx);
            if self.lessons.is_empty() {
                ctx.say(delivered);
            } else {
                self.lessons.insert(0, delivered);
            }
            return;
        }
        // Points and bonuses are in the score sound and on Tab; out loud
        // it's just where to next.
        ctx.say(format!("Delivered! {}", self.next_house_line()));
        if !waiting.is_empty() {
            ctx.say_queued("The geese waited for you. Boost!");
        }
    }

    fn end(&mut self, ctx: &mut Ctx<ChristmasGame>, out_of_hearts: bool) {
        if self.stage.is(Stage::Over) {
            return;
        }
        self.stage.set(ctx, Stage::Over);
        self.stop_flight_sounds(ctx);
        self.stop_room_sounds(ctx);
        ctx.stop_rumble();
        ctx.replace(Results::new(
            self.run.mode,
            self.run.score,
            self.run.delivered,
            out_of_hearts,
        ).with_streak(self.run.best_streak));
    }

    fn status(&self) -> String {
        let place = match self.stage.get() {
            Stage::Flying => self.where_house(),
            Stage::Inside => self.room.as_ref().map_or_else(String::new, |r| {
                // Tab mid-footsteps mustn't bury the one thing that matters.
                if r.footsteps_on() && r.coming().is_none() && !r.looking() {
                    format!("Freeze! Footsteps. {}", r.describe())
                } else {
                    r.describe()
                }
            }),
            Stage::Down => "Sliding down the chimney.".into(),
            Stage::Up => "Climbing back up the chimney.".into(),
            Stage::Over => String::new(),
        };
        format!("{place} {}", self.run.status())
    }
}

impl State<ChristmasGame> for Play {
    fn name(&self) -> &'static str {
        "play"
    }

    fn enter(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        if self.started {
            return;
        }
        self.started = true;
        ctx.audio.play_music(Some("music/flight"), true);
        self.start_flight_sounds(ctx);
        let s = &self.sky.sleigh;
        self.ear = (Vec3::new(s.x as f32, s.y as f32, s.z as f32), s.heading as f32);
        ctx.audio.set_listener(self.ear.0, self.ear.1);
        if self.run.mode == Mode::Practice {
            let c = |a| crate::control_name(ctx, a);
            let line = format!(
                "Welcome to the simulator! There's no clock and no score, and nothing in here costs you a heart. What's a heart? It's a life! Ho ho hooo! You get three on a real night. First stop, the {}. Hear that crackling chimney? That's their house. {} and {} turn. Keep turning till the crackle's right in front of you.",
                self.family(),
                words::cap(&c(Act::Left)),
                c(Act::Right)
            );
            teach(&mut self.lessons, line);
            self.show_lessons(ctx);
            return;
        }
        let night = match self.run.mode {
            Mode::Eve => "It's 9 PM on Christmas Eve. You've got till sunrise. Go!",
            _ => "Just you and three hearts. Good luck.",
        };
        ctx.say(format!(
            "{night} Up, up and away! {}",
            self.next_house_line().replacen("Next:", "First stop:", 1)
        ));

    }

    fn exit(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        self.stop_flight_sounds(ctx);
        self.stop_room_sounds(ctx);
    }

    fn resume(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        if std::mem::take(&mut self.in_lesson) {
            // Back from a practice lesson: what to do now, no status.
            if let Some(line) = self.after.take() {
                ctx.say(line);
                self.talk_for = TALK_NEW - 2.0;
            }
            if self.room.as_ref().is_some_and(Room::can_place) {
                self.carry = Some(0.0);
            }
            self.show_lessons(ctx);
        }
    }

    fn touch_mode(&self) -> TouchMode {
        TouchMode::Play
    }

    fn handle_input(&mut self, ctx: &mut Ctx<ChristmasGame>, event: &InputEvent) {
        if event.is_repeat() || self.stage.is(Stage::Over) {
            return;
        }
        if crate::music_keys(ctx, event) {
            return;
        }
        if event.pressed() == Some(Key::Escape) {
            let section = if self.stage.is(Stage::Inside) { "Inside the house" } else { "Flying" };
            ctx.push(crate::pause::Pause::with_help(section));
            return;
        }
        let Some(action) = ctx.action_for(event) else { return };
        match (self.stage.get(), action) {
            (Stage::Inside, Act::Action) => {
                if let Some(room) = &mut self.room {
                    let e = room.act();
                    self.on_room(ctx, e);
                }
            }
            (Stage::Flying, Act::Action) => self.flash(ctx),
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx<ChristmasGame>, dt: f64) {
        self.update_play(ctx, dt);
        self.show_lessons(ctx);
        self.snapshot();
    }

    fn lines(&self, _ctx: &Ctx<ChristmasGame>) -> Vec<String> {
        vec![self.status()]
    }

    fn phase(&self) -> Option<&'static str> {
        Some(self.stage.name())
    }

    fn help(&self, ctx: &Ctx<ChristmasGame>) -> String {
        self.help_line(ctx)
    }
}

impl Play {
    fn update_play(&mut self, ctx: &mut Ctx<ChristmasGame>, dt: f64) {
        // JAWS re-sends a held arrow as taps; when our hook isn't in front of
        // it, keep a held key held through those taps.
        let jaws = ctx.speech.backend_name().eq_ignore_ascii_case("jaws");
        ctx.held.set_bridge(jaws && !crate::keyhook::active());
        if self.stage.is(Stage::Over) {
            return;
        }
        if let Some(h) = self.run.tick(dt) {
            ctx.audio.play("sfx/church", Bus::AMBIENCE);
            ctx.say_queued(format!("{}.", words::hour_name(h)));
        }
        if self.run.sunrise() {
            ctx.say("The sun's coming up! That's it, that's the night.");
            self.end(ctx, false);
            return;
        }
        let diff = self.run.difficulty();
        match self.stage.get() {
            Stage::Flying => {
                let (x, y) = Self::stick(ctx);
                let (x, mut y) = straighten(x, y);
                if self.climb_latch {
                    if y.abs() < 0.2 {
                        self.climb_latch = false;
                    }
                    y = 0.0;
                }
                let fly = Fly {
                    turn: x,
                    climb: y,
                    boost: ctx.action_held(Act::Boost),
                    brake: ctx.action_held(Act::Brake),
                };
                let events = self.sky.step(fly, dt, diff, &mut self.rng);
                for e in events {
                    self.on_sky(ctx, e);
                    if !self.stage.is(Stage::Flying) {
                        return;
                    }
                }
                self.update_flight_sound(ctx, dt);
                if self.run.mode == Mode::Practice {
                    self.practice_flight(ctx, dt);
                    if self.lessons.is_empty() {
                        self.talk_down(ctx, dt);
                    }
                } else {
                    self.coach(ctx, dt);
                }
            }
            Stage::Down => {
                self.timer -= dt;
                if self.timer <= 0.0 {
                    self.go_inside(ctx);
                }
            }
            Stage::Inside => {
                let (x, y) = Self::stick(ctx);
                let (mut x, mut y) = straighten(x, y);
                if self.walk_lock {
                    if x == 0.0 && y == 0.0 {
                        self.walk_lock = false;
                    } else {
                        (x, y) = (0.0, 0.0);
                    }
                }
                let Some(room) = &mut self.room else { return };
                if std::mem::take(&mut self.retry_dog) {
                    room.retry_dog(4.0);
                }
                if std::mem::take(&mut self.retry_steps) {
                    room.retry_steps(4.0);
                }
                let holding = ctx.action_held(Act::Action);
                let mut events = room.step(Walk { x, y }, holding, dt, diff);
                if let Some(t) = &mut self.carry {
                    *t += dt;
                    if !holding || !room.can_place() {
                        self.carry = None;
                    } else if *t >= CARRY_HOLD {
                        self.carry = None;
                        events.push(room.act());
                    }
                }
                // Your ears glide after you rather than jumping a step at a
                // time, so things right beside you turn smoothly as you pass.
                let pos = Self::room_pos((room.x, room.y));
                let k = 1.0 - (-dt / EAR_GLIDE).exp() as f32;
                let e = self.ear.0;
                let ear = Vec3::new(e.x + (pos.x - e.x) * k, e.y + (pos.y - e.y) * k, e.z + (pos.z - e.z) * k);
                ctx.audio.set_listener(ear, 0.0);
                self.ear = (ear, 0.0);
                self.place_room_sounds(ctx, dt);
                for e in events {
                    self.on_room(ctx, e);
                    if !self.stage.is(Stage::Inside) {
                        return;
                    }
                }
                if self.lessons.is_empty() {
                    self.talk_back(ctx, dt);
                }
            }
            Stage::Up => {
                self.timer -= dt;
                if self.timer <= 0.0 {
                    self.take_off(ctx);
                }
            }
            Stage::Over => {}
        }
    }

    fn help_line(&self, ctx: &Ctx<ChristmasGame>) -> String {
        let c = |a| crate::control_name(ctx, a);
        match self.stage.get() {
            Stage::Inside => format!(
                "Walk with {}, {}, {} and {}. Find the tree by its lights and hold {} to set the presents down. Then go back to the fireplace and press {} again to climb out. If a kid calls out, freeze. If someone's coming downstairs, get out or get into a corner and keep still. If a dog growls, press {} for a treat.",
                c(Act::Up), c(Act::Down), c(Act::Left), c(Act::Right),
                c(Act::Action), c(Act::Action), c(Act::Action)
            ),
            _ => format!(
                "{} Head for the crackling chimney. Once you're close, pings tell you your height. The higher the ping, the higher you are. When they chime, you're low enough, so brake and fly over the chimney. When a plane's coming, climb or dive out of its way.",
                self.fly_controls(ctx)
            ),
        }
    }
}

// -- practice --------------------------------------------------------------

const TIP_AHEAD: u32 = 1;
const TIP_PINGS: u32 = 2;
const TIP_CHIME: u32 = 4;
const TIP_DONE: u32 = 8;
const TIP_BRAKE: u32 = 16;

impl Play {
    /// The lesson a practice house teaches, by how many you've done.
    fn practice_plan(&mut self) -> Plan {
        let base = Plan::empty();
        match self.run.delivered {
            0 => base,
            1 => Plan { dog: true, ..base },
            2 => Plan { steps: true, presents: 2, ..base },
            3 => Plan { steps: true, presents: 2, ..base },
            4 => Plan { cat: true, cookies: true, presents: 2, ..base },
            _ => Plan::random(&mut self.rng, 3.0),
        }
    }

    fn practice_room_line(&self, ctx: &Ctx<ChristmasGame>) -> Option<String> {
        if self.run.mode != Mode::Practice {
            return None;
        }
        let act = crate::control_name(ctx, Act::Action);
        let fam = self.family();
        Some(match self.run.delivered {
            0 => format!("Down the chimney! You're in the {fam}' living room, right by the fireplace. Hear the buzzing lights and that jingly ornament? That's the tree. Walk over to it. You never turn in a house, you just step forward, back, left or right."),
            1 => format!("The {fam} have a dog. When it growls, press {act} quick to toss it a treat. Then do the present like last time. Dogs love me. You're not me, so I'm giving you treats. Anyway, Santa rule number one is don't wake people up. Ho ho hooo! Dogs bark, so surely you can put that together!"),
            2 => format!("Somebody at the {fam}' is a light sleeper, and you've got two presents this time. When you hear them coming down the stairs, you've got a few seconds. Either finish up and get back up the chimney, or hide in a corner. The corner jingles when you're in it. Then don't move a muscle till they go back to bed. Rustling paper counts as moving. Ask me how I know. Just know that if you hide, they take time to search the house. That's precious time you could be making people happy. But if you rush it, they see you. Remember what we talked about? We didn't? Santa is never seen. Ho ho hooo!"),
            3 => format!("The {fam}' kid is supposed to be asleep. Yeah, right. Hiding in a corner is for grown-ups. With a kid, there's no time. If you hear \"Mom? Is that Santa?\", freeze right where you are. Let go of everything, even the present, and wait till they go back to bed. You can yell at a kid ten times to clean their room and they won't hear you. One squeaky floorboard, though? Every time. Ho ho hooo!"),
            4 => format!("There's a cat in here, purring somewhere on the floor. Walk around him, not through him. And since cats are a real pain, he'll get up and come after you, too. Be quick. You might have to lead him away from the tree first. There's also a plate of cookies. Follow the clinking and press {act} to eat. On a real night, that wins you back a heart. PS, Santa is a dog person. Stupid cats. Except Bynx. And Chomper. The rest of them can drink spoiled milk! Ho ho hooo!"),
            _ => format!("The {fam}' living room."),
        })
    }

    /// Santa's tips while you fly, each said once, when it fits.
    fn practice_flight(&mut self, ctx: &mut Ctx<ChristmasGame>, dt: f64) {
        self.tip_cd = (self.tip_cd - dt).max(0.0);
        let s = self.sky.sleigh.clone();
        let h = self.sky.house.clone();
        let bearing = s.bearing_to(h.x, h.y);
        let d = self.sky.distance_to_house();
        let above = self.sky.above_roof();
        let down = crate::control_name(ctx, Act::Down);

        if let Some((left, kind)) = &mut self.lesson_timer {
            *left -= dt;
            if *left <= 0.0 && d > sky::YARD + 60.0 {
                let kind = *kind;
                self.lesson_timer = None;
                let events = self.sky.send(kind, &mut self.rng);
                for e in events {
                    self.on_sky(ctx, e);
                }

            }
        }
        if let Some(left) = &mut self.star_timer {
            *left -= dt;
            if *left <= 0.0 && self.sky.star.is_none() && d > sky::YARD + 60.0 {
                self.star_timer = None;
                for e in self.sky.send_star(&mut self.rng) {
                    self.on_sky(ctx, e);
                }
            }
        }
        if self.tips & TIP_DONE != 0 {
            return;
        }
        if bearing.abs() < 12.0 && d > sky::APPROACH && self.tips & TIP_AHEAD == 0 && self.tip_cd == 0.0 {
            self.tips |= TIP_AHEAD;
            teach(&mut self.lessons, "There you go, it's dead ahead. Keep the crackle in front of you and the reindeer do the rest. Well, they don't, actually. Ho ho hooo!");
            return;
        }
        if bearing.abs() > 110.0 && d > 20.0 {
            self.behind_for += dt;
            if self.behind_for > 2.5 && self.tip_cd == 0.0 {
                self.tip_cd = 12.0;
                self.behind_for = 0.0;
                teach(&mut self.lessons, "It's behind you now. Keep turning till it's back in front.");
                return;
            }
        } else {
            self.behind_for = 0.0;
        }
        if d < sky::APPROACH && self.tips & TIP_PINGS == 0 {
            self.tips |= TIP_PINGS;
            teach(&mut self.lessons, format!(
                "Those pings tell you how high you are over their roof. The higher the ping, the higher you are. Hold {down} till the pings turn into a chime. See? Told you they don't do it all."
            ));
            return;
        }
        if d < sky::YARD && self.tips & TIP_BRAKE == 0 {
            self.tips |= TIP_BRAKE;
            let brake = crate::control_name(ctx, Act::Brake);
            teach(&mut self.lessons, format!(
                "This is their yard, so it's time to brake. Hold {brake} down and keep holding it till you land. Don't just tap it, because the second you let go, the reindeer speed right back up. Come in too fast and you bounce off the roof. I did that once, and Dasher still brings it up. Ho ho hooo!"
            ));
            self.after = Some(format!("Okay, hold {brake} now, till you land."));
            return;
        }
        if (0.0..=sky::LAND_WINDOW).contains(&above) && d < sky::YARD && self.tips & TIP_CHIME == 0 {
            self.tips |= TIP_CHIME;
            teach(&mut self.lessons, format!("Chime! Let go of {down} and fly right over the chimney."));
        }
    }

    /// Practice, the first landing and any after a miss: Santa talks you
    /// down, a few words at a time. The way to turn first, then your height.
    fn talk_down(&mut self, ctx: &mut Ctx<ChristmasGame>, dt: f64) {
        self.talk_for += dt;
        let d = self.sky.distance_to_house();
        if d > sky::APPROACH || self.run.delivered > 0 && self.sky.tries == 0 {
            self.talk_last.clear();
            return;
        }
        let h = &self.sky.house;
        let b = self.sky.sleigh.bearing_to(h.x, h.y);
        let above = self.sky.above_roof();
        let over = above - sky::LAND_WINDOW;
        let side = if b < 0.0 { "left" } else { "right" };
        if d > sky::MISS_AWAY {
            self.talk_near = 0.0;
        } else if d < sky::MISS_NEAR {
            self.talk_near += dt;
        }
        let circling = self.talk_near > TALK_CIRCLING && (b.abs() > 90.0 || self.talk_last == "out");
        // The kind of call, so a changing number isn't a new one.
        let (kind, line) = if above < 0.5 {
            ("low", "Too low, climb!".to_string())
        } else if circling {
            let down = if over > 0.5 { format!(" Come down, {}.", words::meters(over)) } else { String::new() };
            ("out", format!("You're past it. Fly straight.{down}"))
        } else if b.abs() > 90.0 {
            (side, format!("Turn around, keep going {side}."))
        } else if b.abs() > 35.0 {
            (side, format!("Turn {side}."))
        } else if b.abs() > 12.0 {
            (if b < 0.0 { "bit left" } else { "bit right" }, format!("A little {side}."))
        } else if over > 0.5 {
            ("high", format!("Come down, {}.", words::meters(over)))
        } else {
            ("good", "Perfect, stay right there.".to_string())
        };
        // The same thing waits a while and "perfect" is only said once. A
        // new one waits a moment, unless it's the one that means stop: past
        // that you'd be through the roof or halfway round again.
        let turns = [side, "left", "right", "bit left", "bit right"];
        let straight = turns.contains(&self.talk_last.as_str()) && !turns.contains(&kind) && kind != "out";
        let same = kind == self.talk_last;
        let wait = if same {
            TALK_REPEAT
        } else if matches!(kind, "good" | "low" | "out") {
            f64::MIN
        } else if straight {
            0.0
        } else {
            TALK_NEW
        };
        if self.talk_for < wait || same && kind == "good" {
            return;
        }
        self.talk_last = kind.to_string();
        self.talk_for = 0.0;
        ctx.say(if straight { format!("Straight. {line}") } else { line });
    }

    /// Practice, with the presents down: which way the fireplace is from
    /// here, in steps. None once you're there.
    fn way_to_fire(&self) -> Option<(&'static str, String)> {
        let room = self.room.as_ref().filter(|r| self.chatty() && r.placed)?;
        let (dx, dy) = (house::FIREPLACE.0 - room.x, house::FIREPLACE.1 - room.y);
        if dx.hypot(dy) < house::FIREPLACE_REACH {
            return None;
        }
        let steps = |m: f64| {
            let n = (m.abs() / house::STRIDE).round().max(1.0) as u32;
            if n == 1 { "1 step".to_string() } else { format!("{n} steps") }
        };
        let side = if dx < 0.0 { "left" } else { "right" };
        Some(if dx.abs() <= house::STRIDE {
            ("back", format!("Straight back, {}.", steps(dy)))
        } else if dy.abs() <= house::STRIDE {
            (side, format!("{}, {}.", words::cap(side), steps(dx)))
        } else {
            (if dx < 0.0 { "back left" } else { "back right" }, format!("Back {}, and {side} {}.", steps(dy), steps(dx)))
        })
    }

    /// Santa talks you back to the fireplace, the way he talks you down.
    fn talk_back(&mut self, ctx: &mut Ctx<ChristmasGame>, dt: f64) {
        self.talk_for += dt;
        let Some((kind, line)) = self.way_to_fire() else { return };
        // Not over somebody on the stairs or a growling dog.
        if self.room.as_ref().is_some_and(|r| r.footsteps_on() || r.growling()) {
            return;
        }
        let wait = if kind == self.talk_last { TALK_REPEAT } else { 0.3 };
        if self.talk_for < wait {
            return;
        }
        self.talk_last = kind.to_string();
        self.talk_for = 0.0;
        ctx.say(line);
    }

    /// Flew by without landing. Practice says why, and what to do about it.
    fn missed(&mut self, ctx: &mut Ctx<ChristmasGame>, miss: sky::Miss) {
        if !self.chatty() {
            if self.coach_cd == 0.0 {
                self.coach_cd = 25.0;
                ctx.say("Missed it. Turn around and come back.");
            }
            return;
        }
        let why = match miss {
            sky::Miss::High(over) => format!("Missed it. You were about {} too high. Turn around, and come down till you hear the chime.", words::meters(over)),
            sky::Miss::Wide => "Missed it. You were low enough, but you went past the side of the chimney. Turn around and come back.".to_string(),
        };
        // Let that get said before the next call.
        self.talk_for = TALK_NEW - 5.0;
        self.talk_last.clear();
        if !self.heard_comet {
            self.heard_comet = true;
            teach(&mut self.lessons, format!("{why} No big deal, I guess. I never miss. The reindeer slow down in the yard, so you can turn pretty tight. Well, they do early in the night. Comet's the navigator, and he gets tired, so the later it gets, the more of the work he leaves to you. He also farts a lot. Be ready for that. Ho ho hooo!"));
        } else {
            ctx.say(why);
        }
    }

    /// After a practice delivery: what the next lesson is.
    fn practice_takeoff(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        match self.run.delivered {
            1 => {
                self.tips |= TIP_DONE;
                teach(&mut self.lessons, "Nice! That's the whole job. Seriously, that's it. Okay, well, that's the job, all right, but there are, well, problems. Ho ho hooo! Each of the next few houses adds one new thing to worry about.");
            }
            5 => {
                let lesson = "Next up, traffic. A plane's coming as soon as I'm done talking. You'll hear which side it's on, and whether it's above you, below you, or right at your height. If it's right at your height, climb or dive, your pick. Geese after that.";
                // Room to fly: the lesson, the plane and the geese all
                // before you reach the yard.
                self.sky.push_house_out(600.0);
                self.traffic_on = true;
                self.lesson_timer = Some((2.0, Kind::Plane));
                teach(&mut self.lessons, lesson);
            }
            n if n >= 6 && self.geese_passed && !self.star_passed => {
                self.sky.push_house_out(400.0);
                if self.star_timer.is_none() {
                    self.star_timer = Some(3.0);
                    teach(&mut self.lessons, "Not so fast. You still owe me a star, and one's on the way.");
                }
            }
            n if n >= 6 && !self.geese_passed => {
                self.sky.push_house_out(400.0);
                self.traffic_hit = None;
                if self.lesson_timer.is_none() {
                    let kind = if self.plane_passed { Kind::Geese } else { Kind::Plane };
                    self.lesson_timer = Some((4.0, kind));
                    teach(&mut self.lessons, "Not so fast. You still owe me some traffic, and it's on the way.");
                }
            }
            n if n >= 6 && self.star_passed && !self.drone_passed => {
                self.sky.push_house_out(400.0);
                if self.sky.drone.is_none() {
                    self.sky.add_drone(&mut self.rng);
                }
                let act = crate::control_name(ctx, Act::Action);
                teach(&mut self.lessons, format!("Last thing, I promise. Delivery drones. Some company's trying to muscle in on Christmas, and their drones circle the roofs so nobody else can land. Rude. This house has one. Listen for the whine. Turn toward it, and when it's right in front of you, press {act}. Rudolph uses that red nose to shine so bright and mess up the drone! Ho ho hoooo! Man, watching someone's air fryer I didn't deliver be late brings me great joy. On a real night, that gets you extra time in Timed mode and points in Endless mode. Then come round and land."));
            }
            n if n >= 6 && !self.practice_done => {
                self.practice_done = true;
                ctx.settings.game.practiced = true;
                ctx.save_settings();
                let comet = if self.heard_comet {
                    "Remember Comet? By the end of the night he's barely helping, so you'll be braking and pulling up on your own, and the roofs feel smaller."
                } else {
                    "One heads up. Comet's the navigator, and he gets tired, so the later it gets, the more of the work he leaves to you. He also farts a lot. Be ready for that. Ho ho hooo! So by the end of the night, you'll be braking and pulling up on your own, and the roofs feel smaller."
                };
                let pause = words::cap(&crate::nav_name(ctx, crate::Nav::Pause));
                teach(&mut self.lessons, format!("And that's practice! You're ready for Christmas Eve. {comet} Fly around in here as long as you like. {pause} pauses, and you can head back to the title from there. Look, I've been doing this for hundreds of years. One vibe coded lesson is all you get. It's easy. You'll be fine!"));
            }
            _ => {}
        }
    }
}


impl Play {
    /// Rudolph's nose: down goes a drone you're facing.
    fn flash(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        match self.sky.zap() {
            sky::Zap::Recharging => {}
            sky::Zap::Missed => {
                ctx.audio.play("sfx/flash", Bus::EFFECTS);
                if self.sky.drone.is_none() && self.chatty() {
                    let brake = crate::control_name(ctx, Act::Brake);
                    ctx.say(format!("That's Rudolph's nose, for drones. There's no land button. Just come in slow, hold {brake}, and fly low over the chimney."));
                }
            }
            sky::Zap::Downed(x, y, z) => {
                ctx.audio.play("sfx/flash", Bus::EFFECTS);
                let p = self.at(Vec3::new(x as f32, y as f32, z as f32));
                ctx.audio.play_at("sfx/drone_down", p, Bus::EFFECTS);
                ctx.rumble(Effect::bump(0.3));
                match self.run.mode {
                    Mode::Eve => {
                        self.run.hold += DRONE_SECONDS;
                        ctx.say(format!("Got it! {} more seconds.", DRONE_SECONDS as u32));
                    }
                    Mode::Endless => {
                        self.run.score += DRONE_POINTS;
                        ctx.say(format!("Got it! {DRONE_POINTS} points."));
                    }
                    Mode::Practice => {
                        self.drone_passed = true;
                        ctx.say("Got it! Now come round and land.");
                    }
                }
            }
        }
    }

    /// Real nights: help a player who keeps missing or circling.
    fn coach(&mut self, ctx: &mut Ctx<ChristmasGame>, dt: f64) {
        self.coach_cd = (self.coach_cd - dt).max(0.0);
        let s = &self.sky.sleigh;
        let h = &self.sky.house;
        let d = self.sky.distance_to_house();
        let bearing = s.bearing_to(h.x, h.y);
        if d < 150.0 {
            let delta = sky::wrap_degrees(bearing - self.last_bearing);
            self.turned += delta.abs();
        } else {
            self.turned = 0.0;
        }
        self.last_bearing = bearing;
        if self.coach_cd > 0.0 {
            return;
        }
        // Lost: with no status key, the game just tells you where the
        // house is, every half minute of a long flight.
        if self.sky.flight_time > 30.0 {
            self.coach_cd = 30.0;
            ctx.say(format!("Lost? {}", self.where_house()));
            return;
        }
        if self.turned > 540.0 {
            self.turned = 0.0;
            self.coach_cd = 25.0;
            let stick = if crate::on_pad(ctx) { " of the stick" } else { "" };
            ctx.say(format!("You're going in circles. Keep turning till the crackle's right in front of you, then let go{stick}."));
        }
    }
}

/// Queue a practice lesson, split into short lines you arrow through.
fn teach(lessons: &mut Vec<String>, text: impl Into<String>) {
    let text = text.into();
    let mut line = String::new();
    for sentence in text.split_inclusive(". ") {
        if !line.is_empty() && line.len() + sentence.len() > 130 {
            lessons.push(line.trim().to_string());
            line.clear();
        }
        line.push_str(sentence);
    }
    if !line.trim().is_empty() {
        lessons.push(line.trim().to_string());
    }
}

impl Play {
    /// Put up whatever lessons this frame queued: the game holds still under it.
    fn show_lessons(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        if self.lessons.is_empty() || self.in_lesson || self.stage.is(Stage::Over) {
            return;
        }
        self.in_lesson = true;
        ctx.push(crate::lesson::Lesson::new(std::mem::take(&mut self.lessons)));
    }
}

/// Seconds: a tap that closes a lesson is shorter than this, a hold isn't.
const CARRY_HOLD: f64 = 0.3;

/// The cat's trill when it's about to pounce: low and cross.
pub(crate) const POUNCE_PITCH: f32 = 0.7;
pub(crate) const POUNCE_VOLUME: f32 = 1.0;

/// Planes and geese, `d` meters off: they roar as they close in, so you know
/// they're about to pass.
fn traffic_volume(d: f64) -> f32 {
    EASY + (1.0 - EASY) * (1.0 - d / 150.0).clamp(0.0, 1.0) as f32
}

/// The cat, `edge` meters off: much louder the last couple of meters, so you
/// hear him before you're on him, and a bit louder when he's after you.
fn purr_volume(edge: f64, stalking: bool) -> f32 {
    let close = (1.0 - edge / CAT_HEARD).clamp(0.0, 1.0) as f32;
    let chase = if stalking { 1.3 } else { 1.0 };
    ((EASY + (1.0 - EASY) * close * close) * chase).min(1.0)
}

/// Somebody on the stairs, `p` of the way down.
pub(crate) fn stairs_volume(p: f64) -> f32 {
    0.25 + 0.75 * p.clamp(0.0, 1.0) as f32
}

/// Easy to find, without sitting on top of everything else.
pub(crate) const DRONE_VOLUME: f32 = 0.7;

/// Seconds between one whip of the branches and the next, while you sink.
pub(crate) const TREES_GAP: f64 = 0.8;

/// Santa's talk-down: how long before he repeats himself, and how soon he'll
/// say something new.
const TALK_REPEAT: f64 = 4.0;
const TALK_NEW: f64 = 1.6;
/// This long right by the chimney without landing is going round it.
const TALK_CIRCLING: f64 = 5.0;

/// A stick pushed less than this is a stick at rest: worn ones don't quite
/// come back to the middle.
const STICK_REST: f64 = 0.1;
/// How far off straight a push can be, as a share of the way you're mostly
/// pushing, and still count as straight.
const STRAIGHT: f64 = 0.45;

/// Nobody pushes a stick perfectly straight, and a bit of down in your left
/// is a dive you never asked for. A push that's mostly one way is only that
/// way; a real diagonal still does both, easing in so there's no jump.
fn straighten(x: f64, y: f64) -> (f64, f64) {
    let slack = STRAIGHT * x.abs().max(y.abs());
    let ease = |v: f64, other: f64| {
        if v.abs() >= other.abs() {
            v
        } else {
            v.signum() * (v.abs() - slack).max(0.0) / (1.0 - STRAIGHT)
        }
    };
    (ease(x, y), ease(y, x))
}

/// How hard the panning leans toward the sides, in degrees at 45: a sound
/// 10 degrees off ends up about 18 off. Smooth at dead ahead, so standing
/// still in front of something doesn't wobble.
const SHARPEN: f64 = 25.0;
/// In the house, pan says how far to the side something is, not its angle:
/// this many meters to your right is all the way right. A meter across is
/// about 30 degrees, so a cat a step to one side is clearly to that side.
const ROOM_PAN_SPAN: f64 = 2.0;
/// Straight behind you in the house, this much quieter again.
const ROOM_BEHIND_DIM: f64 = 0.15;
/// Seconds for your ears to catch up with a step in the house.
const EAR_GLIDE: f64 = 0.12;
/// Real 3D in the house: degrees a second a room sound can swing round
/// you, and how quickly it eases toward where it really is.
const ROOM_TURN: f64 = 300.0;
const ROOM_TURN_EASE: f64 = 0.06;
/// Meters: closer than this you're on top of it, and it holds its direction.
const ROOM_ON_TOP: f64 = 0.35;
/// Meters: closer than this, nothing in the house sounds behind you.
const ROOM_SETTLE: f64 = 0.6;

/// Inside, things behind you are quieter on top of the engine's muffle,
/// so walking back to the fireplace sounds like it's behind you.
fn behind_dim(me: (f64, f64), at: (f64, f64)) -> f32 {
    // Real 3D says behind on its own.
    if crate::hrtf::HRTF_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) {
        return 1.0;
    }
    let (dx, dy) = (at.0 - me.0, at.1 - me.1);
    let flat = dx.hypot(dy);
    if flat <= ROOM_SETTLE || dy >= 0.0 {
        return 1.0;
    }
    (1.0 - ROOM_BEHIND_DIM * (-dy / flat)) as f32
}

/// The house: you never turn, you walk across and along. So the pan is
/// how far across the thing is, in meters, and the same at any distance:
/// half right means a meter and a half to walk right, whether it's a step
/// ahead or across the room. Behind stays behind, so it's still muffled.
fn beside(ear: Vec3, p: Vec3, span: f64) -> Vec3 {
    let (dx, dy) = ((p.x - ear.x) as f64, (p.y - ear.y) as f64);
    let flat = dx.hypot(dy);
    if flat < 1e-6 {
        return p;
    }
    let pan = (dx / span).clamp(-1.0, 1.0);
    let across = pan * flat;
    // Within about half a meter it counts as in front, so a small step
    // across it doesn't flip it to muffled-behind and back.
    let behind = dy < 0.0 && flat > ROOM_SETTLE * span / ROOM_PAN_SPAN;
    let along = (flat * flat - across * across).max(0.0).sqrt() * if behind { -1.0 } else { 1.0 };
    Vec3::new(ear.x + across as f32, ear.y + along as f32, p.z)
}

/// `p` moved round the listener so its angle from dead ahead (or dead
/// behind) is exaggerated, at the same distance and height. Within `near`
/// it eases back toward the middle: right up against something, it's in
/// front of you, not hard left one step and hard right the next.
fn sharpen(ear: Vec3, facing: f32, p: Vec3, near: f64) -> Vec3 {
    let (dx, dy) = ((p.x - ear.x) as f64, (p.y - ear.y) as f64);
    let (s, c) = (facing as f64).to_radians().sin_cos();
    let right = dx * c - dy * s;
    let ahead = dx * s + dy * c;
    let flat = right.hypot(ahead);
    if flat < 1e-6 {
        return p;
    }
    let a = right.atan2(ahead).to_degrees().abs();
    let mut bent = a + SHARPEN * (2.0 * a).to_radians().sin();
    let k = (flat / near).min(1.0);
    bent = if bent <= 90.0 { bent * k } else { 180.0 - (180.0 - bent) * k };
    let t = bent.to_radians() * right.signum();
    let (r2, a2) = (flat * t.sin(), flat * t.cos());
    Vec3::new(
        ear.x + (c * r2 + s * a2) as f32,
        ear.y + (-s * r2 + c * a2) as f32,
        p.z,
    )
}

impl Play {
    /// Practice traffic: after one goes by, the next one, or the same again
    /// if it hit you.
    fn next_traffic(&mut self) {
        match self.traffic_hit.take() {
            Some(kind) => {
                let line = match kind {
                    Kind::Plane => "Okay, here comes another one. When it says right at your height, climb or dive, and don't wait around.",
                    Kind::Geese => "Here come the geese again. They fly straight at you, so climb over them or turn away as soon as you hear the honking. They're aggressive little buggers, too, so you might have to outrun them for a bit. Boost! Oh, and if you land before they catch you, they're usually gone by the time you come back out.",
                };
                teach(&mut self.lessons, line);
                self.lesson_timer = Some((2.0, kind));
            }
            None if !self.plane_passed => {
                self.plane_passed = true;
                teach(&mut self.lessons, "Nice dodge! Now the geese. They steer right at you, so climb hard over them or turn away. And if they turn around and come after you, boost, or they'll follow you to the next house.");
                self.lesson_timer = Some((2.0, Kind::Geese));
            }
            None => {
                self.geese_passed = true;
                self.star_timer = Some(2.0);
                teach(&mut self.lessons, "That's it for traffic! Now the fun part, stars. When you hear a blink blink, a star just showed up, somewhere between you and the next house. Turn toward the twinkle. Once you're facing it, the pings lock onto the star. The higher the ping, the higher you are. When it chimes, you're level with it, so fly right through. Turn back to the house and the pings are the roof's again.");
            }
        }
    }
}

#[cfg(test)]
mod pan_tests {
    use super::*;

    fn angle(ear: Vec3, facing: f32, p: Vec3) -> f64 {
        let (s, c) = (facing as f64).to_radians().sin_cos();
        let (dx, dy) = ((p.x - ear.x) as f64, (p.y - ear.y) as f64);
        (dx * c - dy * s).atan2(dx * s + dy * c).to_degrees()
    }

    #[test]
    fn a_little_off_center_sounds_clearly_off_and_the_sides_stay_put() {
        let ear = Vec3::new(5.0, -3.0, 2.0);
        for facing in [0.0f32, 37.0, 200.0] {
            for (want, got_near) in [(10.0, 18.6), (-10.0, -18.6), (90.0, 90.0), (0.0, 0.0), (170.0, 161.4), (180.0, 180.0)] {
                let t = (facing as f64 + want).to_radians();
                let p = Vec3::new(ear.x + 20.0 * t.sin() as f32, ear.y + 20.0 * t.cos() as f32, 7.0);
                let q = sharpen(ear, facing, p, 5.0);
                let got = angle(ear, facing, q);
                let diff = sky::wrap_degrees(got - got_near).abs();
                assert!(diff < 2.5, "facing {facing}, {want} became {got}");
                let d0 = (p - ear).length();
                assert!(((q - ear).length() - d0).abs() < 0.01);
                assert_eq!(q.z, 7.0);
            }
        }
        // Right up close, a sound off to the side settles toward the middle.
        let p = Vec3::new(ear.x + 0.5, ear.y + 0.5, 0.0);
        let got = angle(ear, 0.0, sharpen(ear, 0.0, p, 5.0));
        assert!(got > 0.0 && got < 15.0, "{got}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mostly_one_way_is_only_one_way_and_diagonals_have_no_jump() {
        assert_eq!(straighten(-0.9, -0.3), (-0.9, 0.0));
        assert_eq!(straighten(0.3, 0.9), (0.0, 0.9));
        assert_eq!(straighten(0.0, 0.0), (0.0, 0.0));
        let (x, y) = straighten(0.7, -0.7);
        assert!((x - 0.7).abs() < 1e-9 && (y + 0.7).abs() < 1e-9);
        // All the way round, a small move of the stick is a small change.
        let at = |deg: f64| straighten(deg.to_radians().cos(), deg.to_radians().sin());
        for d in 0..360 {
            let (a, b) = (at(d as f64), at(d as f64 + 1.0));
            assert!((a.0 - b.0).abs() < 0.06 && (a.1 - b.1).abs() < 0.06, "{d}: {a:?} {b:?}");
        }
    }

    /// The engine stops at 1.0, so anything that swells has to do it below
    /// that, or it sits at one volume the whole way in.
    #[test]
    fn things_get_louder_the_whole_way_in() {
        let rises = |name: &str, steps: Vec<f32>| {
            assert!(steps.windows(2).all(|w| w[1] > w[0]), "{name} stops rising: {steps:?}");
            assert!(steps.iter().all(|v| (0.2..=1.0).contains(v)), "{name} out of range: {steps:?}");
            assert_eq!(steps.last(), Some(&1.0), "{name}");
        };
        rises("traffic", (0..=15).rev().map(|d| traffic_volume(d as f64 * 10.0)).collect());
        rises("purr", (0..=6).rev().map(|e| purr_volume(e as f64 * 0.5, false)).collect());
        rises("stairs", (0..=10).map(|p| stairs_volume(p as f64 / 10.0)).collect());
        assert!(purr_volume(9.0, true) > purr_volume(9.0, false));
        const { assert!(POUNCE_VOLUME > EASY && POUNCE_VOLUME <= 1.0) };
    }
}
