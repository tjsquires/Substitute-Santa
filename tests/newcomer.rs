//! A newcomer's playthrough: a small script runner that plays the game the
//! way a first-time player would, by ear, and prints what they'd hear.
//!
//! Run the recorded playthroughs (first_launch, practice_flight,
//! christmas_eve, endless):
//!   cargo test --release --test newcomer -- --ignored --nocapture --exact practice_flight
//! or any script of your own:
//!   NEWCOMER_START=title NEWCOMER_SCRIPT=path/to/script.txt \
//!   cargo test --release --test newcomer -- --ignored --nocapture --exact play
//!
//! NEWCOMER_START is `title`, or `practice:SEED`, `eve:SEED`, `endless:SEED`
//! (optionally `eve:SEED:ELAPSED` to start partway into the night).
//! The game is seeded, so the same script replays the same night.
//!
//! Practice lessons are read a line at a time (Down arrow) and closed with
//! Space, the way a player would, unless `lessons off`.
//!
//! Script lines (one per line, `#` for comments):
//!   night SECS [HOUSES]  fly and do houses by ear till the night's over
//!   fly SECS             one approach by ear: taps toward the crackle,
//!                        dives on high pings, lets go on the chime, brakes
//!                        in the yard, dodges called-out traffic, and goes
//!                        for a star when it blinks (`stars off` not to)
//!   house SECS           one living room by ear: cookies, tree, fireplace,
//!                        reacting to the kid, the stairs, the dog and the cat
//!   walkto NAME SECS     walk toward a looping room sound by its pan and muffle
//!   press KEY            a key goes down and up (Return, Escape, Space,
//!                        Up, Down, Left, Right, Z, LShift, F1, Home, ...)
//!   tap KEY SECS         hold one key for SECS, then let go
//!   hold KEY [KEY...]    keep keys down
//!   let KEY [KEY...]     let keys up; `letall` lets everything up
//!   wait SECS            let time pass
//!   until TEXT ; SECS    wait till a line containing TEXT is spoken (or a
//!                        sound whose name contains TEXT plays), at most SECS
//!   look SECS | off      how often to describe the sounds that keep playing
//!   steer SECS, steertap SECS   turn toward the chimney by its pan
//!   reflex on            outside `house`: freeze on "Freeze!", treat on a growl
//!   freezelag SECS       seconds from "Freeze!" to letting go
//!   say TEXT             a note in the log
//!   truth                print the game's real numbers (for telling a bug
//!                        from a design choice afterwards, never for playing)

use christmas::play::{Play, Probe};
use christmas::{ChristmasGame, Mode, Title};
use hearken::{Call, Headless, InputEvent, Key, Mix};
use std::collections::{BTreeMap, VecDeque};

const DT: f64 = 1.0 / 30.0;
/// A newcomer's screen reader, in characters a second.
const READ_RATE: f64 = 16.0;
/// Seconds from hearing to pressing.
const REACT: f64 = 0.5;

fn key(name: &str) -> Key {
    match name.to_ascii_lowercase().as_str() {
        "return" | "enter" => Key::Return,
        "escape" | "esc" => Key::Escape,
        "tab" => Key::Tab,
        "space" => Key::Space,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "z" => Key::Z,
        "lshift" | "shift" => Key::LShift,
        "f1" => Key::F1,
        "f2" => Key::F2,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "w" => Key::W,
        "a" => Key::A,
        "s" => Key::S,
        "d" => Key::D,
        "y" => Key::Y,
        "n" => Key::N,
        "q" => Key::Q,
        "p" => Key::P,
        other => panic!("unknown key {other}"),
    }
}

fn side(pan: f32) -> &'static str {
    match pan {
        p if p < -0.6 => "far left",
        p if p < -0.25 => "left",
        p if p < -0.08 => "a bit left",
        p if p <= 0.08 => "center",
        p if p <= 0.25 => "a bit right",
        p if p <= 0.6 => "right",
        _ => "far right",
    }
}

fn loudness(g: f32) -> &'static str {
    match g {
        g if g < 0.05 => "barely audible",
        g if g < 0.15 => "faint",
        g if g < 0.35 => "quiet",
        g if g < 0.65 => "clear",
        _ => "loud",
    }
}

fn describe(m: &Mix) -> String {
    let mut s = format!("{}, {} [pan {:+.2} gain {:.2}]", side(m.pan), loudness(m.gain), m.pan, m.gain);
    if let Some(hz) = m.lowpass_hz {
        if hz < 9000.0 {
            s.push_str(", muffled");
        }
    }
    if let Some(r) = m.relative {
        if r.z > 1.5 {
            s.push_str(", above");
        } else if r.z < -1.5 {
            s.push_str(", below");
        }
    }
    if (m.pitch - 1.0).abs() > 0.03 {
        s.push_str(&format!(", pitch {:.2}", m.pitch));
    }
    s
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum HouseMode {
    Walk,
    /// The kid's up: nothing moves.
    Freeze,
    /// A grown-up's coming: off to a corner.
    Hide,
    /// In the corner, still.
    Hidden,
    /// Away from the cat.
    Flee,
}

fn muffled(m: &Mix) -> bool {
    m.lowpass_hz.is_some_and(|hz| hz < 9000.0)
}

/// The keys a player holds to walk to a sound: across toward its side,
/// back if it's muffled, ahead if it isn't (unless it's off to one side,
/// then across first).
fn toward(m: &Mix) -> Vec<Key> {
    let mut k = Vec::new();
    if m.pan > 0.12 {
        k.push(Key::Right);
    } else if m.pan < -0.12 {
        k.push(Key::Left);
    }
    if muffled(m) {
        k.push(Key::Down);
    } else if m.pan.abs() < 0.7 {
        k.push(Key::Up);
    }
    k
}

/// Away from a sound: the other side, and the other way along.
fn away(m: &Mix) -> Vec<Key> {
    let across = if m.pan > 0.0 { Key::Left } else { Key::Right };
    let along = if muffled(m) { Key::Up } else { Key::Down };
    vec![across, along]
}

fn short(key: &str) -> &str {
    key.rsplit('/').next().unwrap_or(key)
}

struct Session {
    h: Headless<ChristmasGame>,
    probe: Option<Probe>,
    t: f64,
    held: Vec<Key>,
    loops: BTreeMap<u64, (String, Mix)>,
    shots: BTreeMap<u64, (String, Mix)>,
    look_every: Option<f64>,
    next_look: f64,
    pings: Vec<(bool, f32)>,
    speaking_until: f64,
    speaking: String,
    seen_speech: usize,
    top: String,
    /// What the ears heard of each loop, for acting on it late.
    memory: VecDeque<(f64, BTreeMap<String, Mix>)>,
    last_turn: Option<Key>,
    matched: bool,
    want: Option<String>,
    /// The latest ping: when, whether it was the chime, its pitch.
    last_ping: Option<(f64, bool, f32)>,
    /// Set when the "down the chimney" sound plays.
    went_down: bool,
    /// Set when the yard sound plays.
    heard_yard: bool,
    /// Room reflexes: freeze on footsteps, treat on a growl.
    reflex: bool,
    /// Lines heard, with when the player acts on them.
    reflex_queue: VecDeque<(f64, String)>,
    reflex_seen: usize,
    in_reflex: bool,
    /// Seconds from hearing "Freeze!" to letting go.
    freeze_lag: f64,
    /// Whether to toss a treat to a growling dog even while frozen.
    treat_frozen: bool,
    /// Go for stars when they blink.
    chase_stars: bool,
    /// Read practice lessons a line at a time and carry on, like a player.
    auto_lessons: bool,
    in_lesson_read: bool,
    /// Set when the "back up the chimney" sound plays.
    went_up: bool,
    /// Set when a star's blink blink plays.
    star_seen: bool,
    /// The night's over: sunrise, or the last heart.
    night_over: bool,
    /// One-shot sounds as they play: when, name, pitch.
    shot_log: VecDeque<(f64, String, f32)>,
    /// What went on, house by house, for the summary at the end.
    stats: Vec<String>,
    stars: (u32, u32),
    hearts_lost: Vec<String>,
}

impl Session {
    fn new(start: &str) -> Session {
        let parts: Vec<&str> = start.split(':').collect();
        let probe = Probe::default();
        let (h, probe) = match parts[0] {
            "title" => (Headless::new((), Title::new()), None),
            m => {
                let mode = match m {
                    "practice" => Mode::Practice,
                    "eve" => Mode::Eve,
                    "endless" => Mode::Endless,
                    _ => panic!("unknown start {m}"),
                };
                let seed = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
                let mut play = Play::with_seed(mode, Some(seed)).with_probe(probe.clone());
                if let Some(e) = parts.get(2).and_then(|s| s.parse().ok()) {
                    play = play.starting_at(e);
                }
                (Headless::new((), play), Some(probe))
            }
        };
        let mut s = Session {
            h,
            probe,
            t: 0.0,
            held: Vec::new(),
            loops: BTreeMap::new(),
            shots: BTreeMap::new(),
            look_every: Some(1.0),
            next_look: 0.0,
            pings: Vec::new(),
            speaking_until: 0.0,
            speaking: String::new(),
            seen_speech: 0,
            top: String::new(),
            memory: VecDeque::new(),
            last_turn: None,
            matched: false,
            want: None,
            last_ping: None,
            went_down: false,
            heard_yard: false,
            reflex: false,
            reflex_queue: VecDeque::new(),
            reflex_seen: 0,
            in_reflex: false,
            freeze_lag: REACT,
            treat_frozen: false,
            chase_stars: true,
            auto_lessons: true,
            in_lesson_read: false,
            went_up: false,
            star_seen: false,
            night_over: false,
            shot_log: VecDeque::new(),
            stats: Vec::new(),
            stars: (0, 0),
            hearts_lost: Vec::new(),
        };
        s.listen();
        s
    }

    fn log(&self, what: &str) {
        println!("[{:6.1}] {what}", self.t);
    }

    fn check(&mut self, text: &str) {
        if let Some(w) = &self.want {
            if text.to_lowercase().contains(w) {
                self.matched = true;
            }
        }
    }

    /// Everything heard since the last call.
    fn listen(&mut self) {
        let top = self.h.app.top_name().to_string();
        if top != self.top {
            self.log(&format!("--- screen: {top}"));
            self.top = top;
        }
        let entries: Vec<_> = self.h.speech.borrow().entries().to_vec();
        for e in entries.iter().skip(self.seen_speech) {
            let chan = format!("{:?}", e.channel);
            let tag = if chan == "Main" { "SAY" } else { "EVT" };
            let mut line = format!("{tag}{} {}", if e.interrupt { "!" } else { ":" }, e.text);
            if e.interrupt && self.t < self.speaking_until - 0.3 && !self.speaking.is_empty() {
                line.push_str(&format!(
                    "    <<cuts off \"{}\" with ~{:.1}s left>>",
                    self.speaking.chars().take(50).collect::<String>(),
                    self.speaking_until - self.t
                ));
            }
            self.log(&line);
            // What the purr sounds like when the game says the cat's close.
            if e.text.starts_with("Cat!") || e.text.contains("stepped on the cat") || e.text.contains("cat got you") {
                if let Some((_, m)) = self.loops.values().find(|(k, _)| short(k) == "purr") {
                    self.log(&format!("    (the purr right now: {})", describe(m)));
                }
            }
            let start = if e.interrupt { self.t } else { self.t.max(self.speaking_until) };
            self.speaking_until = start + e.text.len() as f64 / READ_RATE;
            self.speaking = e.text.clone();
            let text = e.text.clone();
            let low = text.to_lowercase();
            if low.contains("that's the night") || low.contains("last heart") {
                self.night_over = true;
            }
            if low.starts_with("star!") {
                self.stars.1 += 1;
            }
            if low.contains(" left.") || low.contains("last heart") {
                if !low.contains("to go") {
                    self.hearts_lost.push(format!("{:.1}: {}", self.t, text.chars().take(70).collect::<String>()));
                }
            }
            self.check(&text);
        }
        self.seen_speech = entries.len();
        let mut ping_chans: Vec<(u64, bool)> = Vec::new();
        for call in self.h.sounds.calls() {
            match call {
                Call::Play { channel, key, mix, looping, .. } => {
                    let ch = channel as u64;
                    if key.starts_with("music/") {
                        self.log(&format!("music starts: {}", short(&key)));
                        continue;
                    }
                    if looping {
                        self.log(&format!("loop starts: {} ({})", short(&key), describe(&mix)));
                        self.loops.insert(ch, (key.clone(), mix));
                    } else if key == "sfx/alt" || key == "sfx/alt_good" {
                        self.shots.insert(ch, (key.clone(), mix));
                        ping_chans.push((ch, key == "sfx/alt_good"));
                    } else {
                        self.log(&format!("sound: {} ({})", short(&key), describe(&mix)));
                        self.shots.insert(ch, (key.clone(), mix));
                    }
                    if key == "sfx/down" {
                        self.went_down = true;
                    }
                    if key == "sfx/yard" {
                        self.heard_yard = true;
                    }
                    if key == "sfx/up" {
                        self.went_up = true;
                    }
                    if key == "sfx/star_appear" {
                        self.star_seen = true;
                        self.stars.0 += 1;
                    }
                    if !looping {
                        self.shot_log.push_back((self.t, short(&key).to_string(), mix.pitch));
                    }
                    let k = key.clone();
                    self.check(&k);
                }
                Call::SetMix { channel, mix, .. } | Call::SetMixRamped { channel, mix, .. } => {
                    if let Some(l) = self.loops.get_mut(&(channel as u64)) {
                        l.1 = mix;
                    }
                    if let Some(l) = self.shots.get_mut(&(channel as u64)) {
                        l.1 = mix;
                    }
                }
                Call::Stop { channel, .. } | Call::Release { channel, .. } => {
                    if let Some((k, _)) = self.loops.remove(&(channel as u64)) {
                        self.log(&format!("loop stops: {}", short(&k)));
                    }
                    self.shots.remove(&(channel as u64));
                }
                _ => {}
            }
        }
        for (ch, chime) in ping_chans {
            let pitch = self.shots.get(&ch).map_or(1.0, |m| m.1.pitch);
            self.pings.push((chime, pitch));
            self.last_ping = Some((self.t, chime, pitch));
        }
        // Speech and sounds are read straight from the capture; the
        // recorder is cleared so its list stays short.
        self.h.sounds.clear();
        let now: BTreeMap<String, Mix> =
            self.loops.values().map(|(k, m)| (short(k).to_string(), *m)).collect();
        self.memory.push_back((self.t, now));
        while self.memory.len() > 2 && self.memory[1].0 <= self.t - REACT {
            self.memory.pop_front();
        }
        if let Some(every) = self.look_every {
            if self.t >= self.next_look {
                self.next_look = self.t + every;
                self.look();
            }
        }
    }

    fn look(&mut self) {
        let mut parts = Vec::new();
        for (k, m) in self.loops.values() {
            let name = short(k);
            if name == "wind" || name == "room" || name == "bells" {
                continue;
            }
            parts.push(format!("{name}: {}", describe(m)));
        }
        if !self.pings.is_empty() {
            let chimes = self.pings.iter().filter(|p| p.0).count();
            let plain: Vec<f32> = self.pings.iter().filter(|p| !p.0).map(|p| p.1).collect();
            let mut s = String::new();
            if !plain.is_empty() {
                s.push_str(&format!(
                    "{} pings pitch {:.2}->{:.2}",
                    plain.len(),
                    plain[0],
                    plain[plain.len() - 1]
                ));
            }
            if chimes > 0 {
                if !s.is_empty() {
                    s.push_str(", ");
                }
                s.push_str(&format!("{chimes} chimes"));
            }
            parts.push(s);
            self.pings.clear();
        }
        if !parts.is_empty() {
            let held: Vec<String> = self.held.iter().map(|k| format!("{k:?}")).collect();
            let held = if held.is_empty() { String::new() } else { format!("  [holding {}]", held.join("+")) };
            let mut truth = String::new();
            if std::env::var("NEWCOMER_TRUTH").is_ok() {
                if let Some(p) = &self.probe {
                    let p = p.borrow();
                    truth = format!("  (truth: me ({:.1}, {:.1}) tree ({:.1}, {:.1}))", p.me.0, p.me.1, p.tree.0, p.tree.1);
                }
            }
            self.log(&format!("  ~ {}{held}{truth}", parts.join(" | ")));
        }
    }

    fn step(&mut self) {
        self.h.frame(DT);
        self.t += DT;
        self.listen();
        if self.reflex && !self.in_reflex {
            self.reflexes();
        }
        if self.auto_lessons && !self.in_lesson_read && self.h.app.top_name() == "lesson" {
            self.read_lesson();
        }
    }

    /// A lesson's up: let go of everything, listen to each line, Down
    /// arrow for the next, Space at the last one, then pick the keys back up.
    fn read_lesson(&mut self) {
        self.in_lesson_read = true;
        let held = self.held.clone();
        for k in &held {
            self.up(*k);
        }
        let mut guard = 0;
        while self.h.app.top_name() == "lesson" && guard < 40 {
            guard += 1;
            let line = self.h.speech.borrow().entries().last().map(|e| e.text.clone()).unwrap_or_default();
            let wait = (self.speaking_until - self.t).max(0.0) + REACT;
            self.wait(wait);
            let k = if line.contains("to keep going") || guard > 30 { Key::Space } else { Key::Down };
            self.h.send(InputEvent::key(k));
            self.listen();
            self.h.send(InputEvent::key_up(k));
            self.listen();
            self.step();
        }
        // Space was for the lesson; anything else, I pick back up.
        for k in held {
            if k != Key::Space {
                self.down(k);
            }
        }
        self.in_lesson_read = false;
    }

    fn reflexes(&mut self) {
        let entries: Vec<_> = self.h.speech.borrow().entries().to_vec();
        for e in entries.iter().skip(self.reflex_seen) {
            let lag = if e.text.to_lowercase().contains("freeze") { self.freeze_lag } else { REACT };
            self.reflex_queue.push_back((self.t + lag, e.text.clone()));
        }
        self.reflex_seen = entries.len();
        while self.reflex_queue.front().is_some_and(|(at, _)| *at <= self.t) {
            let (_, line) = self.reflex_queue.pop_front().unwrap();
            let low = line.to_lowercase();
            self.in_reflex = true;
            if low.starts_with("freeze") || low.contains("freeze!") {
                let held = self.held.clone();
                self.log(&format!("(I freeze, letting go of {held:?})"));
                for k in held.clone() {
                    self.up(k);
                }
                self.want = Some("went back to bed".into());
                self.matched = false;
                let end = self.t + 20.0;
                let mut seen = self.h.speech.borrow().entries().len();
                let mut treat_at: Option<f64> = None;
                while !self.matched && self.t < end {
                    self.step();
                    let entries: Vec<_> = self.h.speech.borrow().entries().to_vec();
                    for e in entries.iter().skip(seen) {
                        if e.text.contains("Busted") || e.text.contains("caught") {
                            self.matched = true;
                        }
                        if self.treat_frozen && e.text.contains("growling") {
                            treat_at = Some(self.t + REACT);
                        }
                    }
                    seen = entries.len();
                    if treat_at.is_some_and(|at| self.t >= at) {
                        treat_at = None;
                        self.log("(frozen, but I press Space for the dog)");
                        self.h.send(InputEvent::key(Key::Space));
                        self.listen();
                        self.h.send(InputEvent::key_up(Key::Space));
                        self.listen();
                    }
                }
                self.want = None;
                self.wait(REACT);
                self.log(&format!("(all clear, I carry on with {held:?})"));
                for k in held {
                    self.down(k);
                }
                // Lines spoken while frozen were heard already.
                let n = self.h.speech.borrow().entries().len();
                self.reflex_seen = n;
                self.reflex_queue.clear();
            } else if low.contains("growling") {
                self.log("(I press Space for the dog)");
                let had = self.held.contains(&Key::Space);
                if had {
                    self.up(Key::Space);
                }
                self.h.send(InputEvent::key(Key::Space));
                self.listen();
                self.h.send(InputEvent::key_up(Key::Space));
                self.listen();
                if had {
                    self.down(Key::Space);
                }
            }
            self.in_reflex = false;
        }
    }

    fn down(&mut self, k: Key) {
        if !self.held.contains(&k) {
            self.h.send(InputEvent::key(k));
            self.held.push(k);
            self.listen();
        }
    }

    fn up(&mut self, k: Key) {
        if let Some(i) = self.held.iter().position(|h| *h == k) {
            self.held.remove(i);
            self.h.send(InputEvent::key_up(k));
            self.listen();
        }
    }

    fn wait(&mut self, secs: f64) {
        let end = self.t + secs;
        while self.t < end - 1e-9 {
            self.step();
        }
    }

    /// A loop as heard REACT seconds ago.
    fn heard(&self, name: &str) -> Option<Mix> {
        self.memory.front().and_then(|(_, m)| m.get(name).copied())
    }

    fn steer(&mut self, secs: f64) {
        let end = self.t + secs;
        let mut next = self.t;
        while self.t < end {
            if self.t >= next {
                next = self.t + 0.25;
                let want = match self.heard("chimney") {
                    None => None,
                    Some(m) => {
                        let behind = m.lowpass_hz.is_some_and(|hz| hz < 9000.0);
                        if behind {
                            self.last_turn.or(Some(if m.pan < 0.0 { Key::Left } else { Key::Right }))
                        } else if m.pan > 0.15 {
                            Some(Key::Right)
                        } else if m.pan < -0.15 {
                            Some(Key::Left)
                        } else {
                            None
                        }
                    }
                };
                for k in [Key::Left, Key::Right] {
                    if Some(k) != want {
                        self.up(k);
                    }
                }
                if let Some(k) = want {
                    self.down(k);
                    self.last_turn = Some(k);
                }
            }
            self.step();
        }
        self.up(Key::Left);
        self.up(Key::Right);
    }

    /// A newcomer who's learned not to hold: little taps toward the
    /// crackle, half a second apart, while also holding whatever else is
    /// held (climb, dive, brake).
    fn steertap(&mut self, secs: f64) {
        let end = self.t + secs;
        while self.t < end {
            let want = match self.heard("chimney") {
                None => None,
                Some(m) => {
                    let behind = m.lowpass_hz.is_some_and(|hz| hz < 9000.0);
                    if behind {
                        Some((if m.pan < 0.0 { Key::Left } else { Key::Right }, 0.5))
                    } else if m.pan > 0.12 {
                        Some((Key::Right, 0.1 + 0.25 * m.pan as f64))
                    } else if m.pan < -0.12 {
                        Some((Key::Left, 0.1 + 0.25 * -m.pan as f64))
                    } else {
                        None
                    }
                }
            };
            if let Some((k, d)) = want {
                self.down(k);
                self.wait(d.min(end - self.t).max(DT));
                self.up(k);
            }
            self.wait(REACT.min((end - self.t).max(DT)));
        }
    }

    /// A newcomer who has done the practice flight: taps toward the
    /// crackle, dives when the pings are high, lets go on the chime, brakes
    /// over the yard, and dodges what the reindeer call out, all half a
    /// second late. Stops on landing.
    fn fly(&mut self, secs: f64) {
        let end = self.t + secs;
        let mut turn_until = 0.0;
        let mut next_turn = self.t;
        let mut dodge: Option<(Key, f64)> = None;
        // "Stay low!" / "Stay high!": the way not to go till the traffic's gone.
        let mut stay: Option<(Key, f64)> = None;
        let mut braking = false;
        self.heard_yard = false;
        let mut height_key: Option<Key> = None;
        let mut pending: VecDeque<(f64, String)> = VecDeque::new();
        let mut seen_speech = self.seen_speech;
        self.went_down = false;
        self.star_seen = false;
        let mut hunting = false;
        while self.t < end {
            if self.night_over {
                break;
            }
            // A blink blink: go for the star by its twinkle, then back to
            // the crackle once it's got or gone.
            if self.star_seen && self.chase_stars {
                self.star_seen = false;
                if !self.heard_yard {
                    hunting = true;
                    self.log("(blink blink: I turn toward the twinkle)");
                }
            }
            if hunting && (!self.loops.values().any(|(k, _)| k.ends_with("/star")) || self.heard_yard) {
                hunting = false;
                self.log("(star's gone: back to the crackle)");
            }
            let target = if hunting { "star" } else { "chimney" };
            // What's been heard, taken in half a second late.
            let entries: Vec<_> = self.h.speech.borrow().entries().to_vec();
            for e in entries.iter().skip(seen_speech) {
                pending.push_back((self.t + REACT + 0.5, e.text.clone()));
            }
            seen_speech = entries.len();
            while pending.front().is_some_and(|(at, _)| *at <= self.t) {
                let (_, line) = pending.pop_front().unwrap();
                if line.starts_with("Plane") || line.starts_with("Geese") {
                    let low = line.to_lowercase();
                    let k = if low.contains("stay low") || low.contains("above you") { Key::Down } else { Key::Up };
                    dodge = Some((k, self.t + 1.3));
                    if low.contains("stay low") {
                        stay = Some((Key::Up, self.t + 9.0));
                    } else if low.contains("stay high") {
                        stay = Some((Key::Down, self.t + 9.0));
                    }
                }
                if line.contains("yard") || line.contains("Hold Z") {
                    braking = true;
                }
                if line.contains("Down the chimney") || line.contains("living room") {
                    for k in self.held.clone() {
                        self.up(k);
                    }
                    return;
                }
            }
            // Height.
            let mut want_h = None;
            if let Some((k, until)) = dodge {
                if self.t < until {
                    want_h = Some(k);
                } else {
                    dodge = None;
                }
            }
            let ping = self.last_ping.filter(|p| self.t - p.0 < 1.5);
            if let (None, Some((_, chime, pitch))) = (want_h, ping) {
                if !chime && pitch > 1.04 {
                    want_h = Some(Key::Down);
                } else if !chime && pitch < 0.97 {
                    want_h = Some(Key::Up);
                }
            }
            if self.heard_yard {
                braking = true;
            }
            // Holding the side the reindeer said, till the traffic's passed.
            let traffic = self.loops.values().any(|(k, _)| k.ends_with("plane") || k.ends_with("geese"));
            if let Some((no, until)) = stay {
                if !traffic || self.t > until {
                    stay = None;
                } else if want_h == Some(no) {
                    want_h = None;
                }
            }
            if want_h != height_key {
                if let Some(k) = height_key {
                    self.up(k);
                }
                if let Some(k) = want_h {
                    self.down(k);
                }
                height_key = want_h;
            }
            if braking {
                self.down(Key::Z);
            }
            // Turning, by taps.
            if self.t >= turn_until {
                self.up(Key::Left);
                self.up(Key::Right);
            }
            if self.t >= next_turn {
                if let Some(m) = self.heard(target) {
                    let behind = m.lowpass_hz.is_some_and(|hz| hz < 9000.0);
                    let k = if m.pan < 0.0 { Key::Left } else { Key::Right };
                    let d = if behind {
                        0.5
                    } else if m.pan.abs() > 0.12 {
                        0.1 + 0.6 * m.pan.abs() as f64
                    } else {
                        0.0
                    };
                    if d > 0.0 {
                        self.down(k);
                        turn_until = self.t + d;
                        next_turn = turn_until + REACT;
                    } else {
                        next_turn = self.t + REACT;
                    }
                } else {
                    next_turn = self.t + REACT;
                }
            }
            self.step();
            if self.went_down {
                break;
            }
        }
        for k in self.held.clone() {
            self.up(k);
        }
    }

    /// Walks toward a looping sound in the room by ear: across by its
    /// pan, back toward it if it's muffled, on ahead if it isn't.
    fn walkto(&mut self, name: &str, secs: f64) {
        let end = self.t + secs;
        let mut next = self.t;
        while self.t < end {
            if self.t >= next {
                next = self.t + 0.25;
                let want = self.heard(name).map(|m| toward(&m)).unwrap_or_default();
                self.hold_only(&want);
            }
            self.step();
        }
        self.hold_only(&[]);
    }

    /// Hold exactly these walking keys (and Space if it's held).
    fn hold_only(&mut self, want: &[Key]) {
        for k in [Key::Left, Key::Right, Key::Up, Key::Down] {
            if !want.contains(&k) {
                self.up(k);
            }
        }
        for k in want {
            self.down(*k);
        }
    }

    fn tap_space(&mut self) {
        let had = self.held.contains(&Key::Space);
        if had {
            self.up(Key::Space);
        }
        self.h.send(InputEvent::key(Key::Space));
        self.listen();
        self.h.send(InputEvent::key_up(Key::Space));
        self.listen();
        if had {
            self.down(Key::Space);
        }
    }

    fn has_loop(&self, name: &str) -> bool {
        self.loops.values().any(|(k, _)| short(k) == name)
    }

    /// A whole living room by ear: the cookies if there are any, the tree,
    /// then the fireplace. Reacts, half a second late, to what's said and
    /// heard: freezes for the kid, hides in a corner (or gets out) for a
    /// grown-up, tosses the dog a treat, walks away from a stalking cat
    /// and steps aside when it's close. Stops once it's back up the
    /// chimney.
    fn house(&mut self, secs: f64) -> bool {
        let end = self.t + secs;
        let was_reflex = std::mem::replace(&mut self.reflex, false);
        while !self.has_loop("fire") && self.t < end && !self.night_over {
            self.step();
        }
        self.went_up = false;
        let mut pending: VecDeque<(f64, String)> = VecDeque::new();
        let mut seen = self.seen_speech;
        self.shot_log.clear();
        let mut mode = HouseMode::Walk;
        let mut ate = false;
        let mut placing = false;
        let mut flee_until = 0.0;
        let mut hide_keys: Vec<Key> = Vec::new();
        let mut next = self.t;
        let mut close_since: Option<f64> = None;
        let mut no_rustle: Option<f64> = None;
        let mut rest_until = 0.0;
        let mut release_at = 0.0;
        let mut almost: Option<(Vec<Key>, f64)> = None;
        let mut last_loud = f64::MIN;
        let mut at_fire_later = false;
        let mut goal_was: Option<&'static str> = None;
        let mut out = false;
        while self.t < end {
            if self.went_up {
                out = true;
                break;
            }
            if self.night_over || !matches!(self.h.app.top_name(), "play" | "lesson") {
                break;
            }
            let entries: Vec<_> = self.h.speech.borrow().entries().to_vec();
            for e in entries.iter().skip(seen) {
                let lag = if e.text.contains("Freeze") { self.freeze_lag } else { REACT };
                pending.push_back((self.t + lag, e.text.clone()));
            }
            seen = entries.len();
            while let Some((at, name, pitch)) = self.shot_log.front().cloned() {
                if at + REACT > self.t {
                    break;
                }
                self.shot_log.pop_front();
                if name == "mrrp" && pitch < 0.8 && mode != HouseMode::Freeze && mode != HouseMode::Hidden {
                    self.log("(that low growl: the cat's about to pounce, I step away)");
                    mode = HouseMode::Flee;
                    flee_until = self.t + 1.0;
                }
                if name == "alt_good" && mode == HouseMode::Hide {
                    self.log("(corner chime: I let go and stand still)");
                    mode = HouseMode::Hidden;
                    self.hold_only(&[]);
                }
            }
            while pending.front().is_some_and(|(at, _)| *at <= self.t) {
                let (_, line) = pending.pop_front().unwrap();
                let low = line.to_lowercase();
                if low.starts_with("freeze") {
                    self.log("(I freeze)");
                    mode = HouseMode::Freeze;
                    placing = false;
                    self.hold_only(&[]);
                    self.up(Key::Space);
                } else if low.starts_with("someone's coming") {
                    let fire = self.heard("fire");
                    let near_fire = fire.is_some_and(|m| m.gain > 0.55);
                    if goal_was == Some("fire") && near_fire {
                        self.log("(footsteps, but I'm nearly at the fireplace: I go for it)");
                    } else {
                        let pan = fire.map_or(0.0, |m| m.pan);
                        let gain = fire.map_or(0.0, |m| m.gain);
                        let across = if pan > 0.05 { Key::Left } else { Key::Right };
                        let along = if gain > 0.4 { Key::Down } else { Key::Up };
                        self.log(&format!(
                            "(footsteps: the fire's {} and {}, so I head for the {:?}-{:?} corner)",
                            side(pan),
                            loudness(gain),
                            along,
                            across
                        ));
                        hide_keys = vec![across, along];
                        mode = HouseMode::Hide;
                        placing = false;
                        self.up(Key::Space);
                    }
                } else if low.contains("went back to bed") || low.starts_with("busted") {
                    mode = HouseMode::Walk;
                    if std::mem::take(&mut at_fire_later) {
                        self.log("(I was at the fireplace when they came: I climb out)");
                        self.tap_space();
                    }
                } else if low.starts_with("dog's growling") {
                    self.log("(I press Space for the dog)");
                    self.tap_space();
                } else if low.starts_with("cat's coming") || low.starts_with("here comes the cat") {
                    if !matches!(mode, HouseMode::Freeze | HouseMode::Hide | HouseMode::Hidden) {
                        self.log("(cat's coming: I walk away from the purr)");
                        mode = HouseMode::Flee;
                        flee_until = self.t + 2.5;
                        placing = false;
                        self.up(Key::Space);
                    }
                } else if low == "cat!" || low.starts_with("cat! it's right") {
                    if mode == HouseMode::Walk {
                        self.log("(cat's right there: I step away from the purr)");
                        mode = HouseMode::Flee;
                        flee_until = self.t + 0.7;
                        placing = false;
                        self.up(Key::Space);
                    }
                } else if low.starts_with("milk and cookies") && !ate && mode == HouseMode::Walk {
                    self.tap_space();
                    ate = true;
                } else if (low == "tree." || low.starts_with("at the tree") || low.contains("made it to the tree"))
                    && mode == HouseMode::Walk
                {
                    self.hold_only(&[]);
                    self.down(Key::Space);
                    placing = true;
                } else if low.starts_with("almost.") {
                    // "Almost. The tree's 2 steps away, at 3 o'clock."
                    let steps: f64 = low
                        .split_whitespace()
                        .find_map(|w| w.parse().ok())
                        .unwrap_or(1.0);
                    let deg = if low.contains("behind you") {
                        180.0
                    } else if let Some(j) = low.find(" o'clock") {
                        low[..j].rsplit(' ').next().and_then(|n| n.parse::<f64>().ok()).unwrap_or(12.0) * 30.0
                    } else {
                        0.0
                    };
                    let (dx, dy) = (f64::sin(deg.to_radians()), f64::cos(deg.to_radians()));
                    let mut keys = Vec::new();
                    if dx > 0.38 {
                        keys.push(Key::Right);
                    } else if dx < -0.38 {
                        keys.push(Key::Left);
                    }
                    if dy > 0.38 {
                        keys.push(Key::Up);
                    } else if dy < -0.38 {
                        keys.push(Key::Down);
                    }
                    self.up(Key::Space);
                    placing = false;
                    almost = Some((keys, self.t + steps * 0.6 / 2.2));
                } else if low.starts_with("you leave") || low.contains("under the tree") {
                    self.up(Key::Space);
                    placing = false;
                } else if low == "fireplace." || low.starts_with("back at the fireplace") {
                    if mode == HouseMode::Walk {
                        self.hold_only(&[]);
                        self.tap_space();
                    } else {
                        // Heard it while frozen: climb out once it's clear.
                        at_fire_later = true;
                    }
                }
            }
            if placing && !self.has_loop("tree") {
                self.up(Key::Space);
                placing = false;
            }
            // Holding Space and no rustle: I'm not at the tree after all.
            if placing && self.held.contains(&Key::Space) && !self.has_loop("wrap") {
                let since = *no_rustle.get_or_insert(self.t);
                if self.t - since > 1.5 {
                    self.log("(no rustling: I let go and look for the tree again)");
                    self.up(Key::Space);
                    placing = false;
                    no_rustle = None;
                }
            } else {
                no_rustle = None;
            }
            if placing && !self.held.contains(&Key::Space) && mode == HouseMode::Walk {
                self.down(Key::Space);
            }
            if self.t >= next {
                next = self.t + 0.25;
                let goal = if !ate && self.has_loop("plate") {
                    "plate"
                } else if self.has_loop("tree") {
                    "tree"
                } else {
                    "fire"
                };
                if goal_was != Some(goal) {
                    goal_was = Some(goal);
                    last_loud = f64::MIN;
                    close_since = None;
                    let m = self.heard(goal);
                    self.log(&format!(
                        "(heading for the {goal}: {})",
                        m.map_or("can't hear it".to_string(), |m| describe(&m))
                    ));
                }
                match mode {
                    HouseMode::Freeze | HouseMode::Hidden => self.hold_only(&[]),
                    HouseMode::Hide => {
                        let k = hide_keys.clone();
                        self.hold_only(&k);
                    }
                    HouseMode::Flee => {
                        if self.t >= flee_until {
                            mode = HouseMode::Walk;
                        } else if let Some(c) = self.heard("purr") {
                            let k = away(&c);
                            self.hold_only(&k);
                        } else {
                            mode = HouseMode::Walk;
                        }
                    }
                    HouseMode::Walk if placing => self.hold_only(&[]),
                    HouseMode::Walk => {
                        let m = self.heard(goal);
                        let mut want = m.map(|m| toward(&m)).unwrap_or_default();
                        // Around the cat: it's loud and on the way.
                        if let (Some(g), Some(c)) = (m, self.heard("purr")) {
                            if c.gain > 0.5 && muffled(&c) == muffled(&g) && (c.pan - g.pan).abs() < 0.35 {
                                want.retain(|k| *k != Key::Left && *k != Key::Right);
                                want.push(if c.pan >= g.pan { Key::Left } else { Key::Right });
                            }
                        }
                        // Loud lately, even if a step just made it muffled.
                        if m.is_some_and(|m| m.gain > 0.45) {
                            last_loud = self.t;
                        }
                        let near = self.t - last_loud < 1.5;
                        if let Some((keys, until)) = almost.clone() {
                            if self.t < until {
                                want = keys;
                            } else {
                                almost = None;
                                want.clear();
                            }
                            self.hold_only(&want);
                        } else if near {
                            // Close now: little steps, listening in between.
                            if self.t >= rest_until {
                                self.hold_only(&want);
                                release_at = self.t + 0.2;
                                rest_until = self.t + 0.2 + REACT;
                            }
                        } else {
                            self.hold_only(&want);
                        }
                        // Right by it but nothing said: try the button.
                        if near {
                            let since = *close_since.get_or_insert(self.t);
                            if self.t - since > 3.0 {
                                close_since = None;
                                self.log("(it sounds right here but nobody said so: I try Space)");
                                if let Some(p) = &self.probe {
                                    let p = p.borrow();
                                    self.log(&format!("    (truth: me {:?} tree {:?})", p.me, p.tree));
                                }
                                if goal == "tree" {
                                    self.hold_only(&[]);
                                    self.down(Key::Space);
                                    placing = true;
                                } else {
                                    self.tap_space();
                                }
                            }
                        } else {
                            close_since = None;
                        }
                    }
                }
            }
            if self.t >= release_at && release_at > 0.0 {
                release_at = 0.0;
                self.hold_only(&[]);
            }
            self.step();
        }
        self.hold_only(&[]);
        self.up(Key::Space);
        self.reflex = was_reflex;
        if !out {
            self.log("(never made it back up the chimney)");
        }
        out
    }

    /// Fly and do houses till the night ends or `houses` are done.
    fn night(&mut self, secs: f64, houses: u32) {
        let end = self.t + secs;
        let mut n = 0;
        while self.t < end && n < houses && !self.night_over {
            n += 1;
            println!("\n==== HOUSE {n} ====");
            let t0 = self.t;
            let lost0 = self.hearts_lost.len();
            let stars0 = self.stars;
            self.fly(240.0);
            if self.night_over {
                self.stats.push(format!("house {n}: night ended in the air after {:.0}s", self.t - t0));
                break;
            }
            if !self.went_down {
                self.stats.push(format!("house {n}: never landed in {:.0}s", self.t - t0));
                continue;
            }
            let t1 = self.t;
            let ok = self.house(150.0);
            self.stats.push(format!(
                "house {n}: flight {:.0}s, room {:.0}s{}, hearts lost {}, stars {}/{}",
                t1 - t0,
                self.t - t1,
                if ok { "" } else { " (stuck)" },
                self.hearts_lost.len() - lost0,
                self.stars.1 - stars0.1,
                self.stars.0 - stars0.0
            ));
            if !ok {
                break;
            }
            self.wait(0.5);
        }
    }

    fn summary(&self) {
        println!("\n==== SUMMARY at {:.1}s ====", self.t);
        for s in &self.stats {
            println!("  {s}");
        }
        println!("  stars got {} of {}", self.stars.1, self.stars.0);
        for h in &self.hearts_lost {
            println!("  heart lost at {h}");
        }
    }

    fn run(&mut self, script: &str) {
        for raw in script.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (cmd, rest) = line.split_once(' ').unwrap_or((line, ""));
            let rest = rest.trim();
            match cmd {
                "press" => {
                    let k = key(rest);
                    self.h.send(InputEvent::key(k));
                    self.listen();
                    self.h.send(InputEvent::key_up(k));
                    self.listen();
                    self.step();
                }
                "tap" => {
                    let (k, s) = rest.split_once(' ').expect("tap KEY SECS");
                    let k = key(k);
                    self.down(k);
                    self.wait(s.trim().parse().unwrap());
                    self.up(k);
                }
                "hold" => rest.split_whitespace().for_each(|k| self.down(key(k))),
                "let" => rest.split_whitespace().for_each(|k| self.up(key(k))),
                "letall" => {
                    for k in self.held.clone() {
                        self.up(k);
                    }
                }
                "wait" => self.wait(rest.parse().unwrap()),
                "until" => {
                    let (text, s) = rest.rsplit_once(';').expect("until TEXT ; SECS");
                    let max: f64 = s.trim().parse().unwrap();
                    self.want = Some(text.trim().to_lowercase());
                    self.matched = false;
                    let end = self.t + max;
                    while !self.matched && self.t < end {
                        self.step();
                    }
                    if !self.matched {
                        self.log(&format!("(gave up waiting for \"{}\")", text.trim()));
                    }
                    self.want = None;
                }
                "look" => {
                    self.look_every = rest.parse().ok();
                    self.next_look = self.t;
                }
                "steer" => self.steer(rest.parse().unwrap()),
                "fly" => self.fly(rest.parse().unwrap()),
                "house" => {
                    self.house(rest.parse().unwrap());
                }
                "night" => {
                    let (s, n) = rest.split_once(' ').unwrap_or((rest, "1000"));
                    self.night(s.trim().parse().unwrap(), n.trim().parse().unwrap());
                }
                "stars" => self.chase_stars = rest == "on",
                "lessons" => self.auto_lessons = rest == "on",
                "steertap" => self.steertap(rest.parse().unwrap()),
                "walkto" => {
                    let (n, s) = rest.split_once(' ').expect("walkto NAME SECS");
                    self.walkto(n, s.trim().parse().unwrap());
                }
                "reflex" => {
                    self.reflex = rest == "on";
                    self.reflex_seen = self.h.speech.borrow().entries().len();
                }
                "freezelag" => self.freeze_lag = rest.parse().unwrap(),
                "treatfrozen" => self.treat_frozen = rest == "on",
                "say" => println!("\n==== {rest} ===="),
                "truth" => {
                    if let Some(p) = &self.probe {
                        let p = p.borrow();
                        self.log(&format!(
                            "(truth: {:?} bearing {:.0} dist {:.0} above roof {:.1} me {:?} tree {:?} delivered {})",
                            p.stage, p.bearing, p.distance, p.above_roof, p.me, p.tree, p.delivered
                        ));
                    }
                }
                other => panic!("unknown command {other}"),
            }
        }
        self.log("(end of script)");
        self.summary();
    }
}

/// Runs a script from a start, printing everything heard.
fn run(start: &str, script: &str) {
    let mut s = Session::new(start);
    s.run(script);
}

/// First launch: the title cursor, Santa's text read with Down (and Up to go
/// back), the first Christmas Eve with nobody touching the keys, the
/// pause menu, its help, and the two-press "Return to the title". (The title seeds the night from the clock, so the houses differ
/// from run to run.)
#[test]
#[ignore]
fn first_launch() {
    run("title", FIRST_LAUNCH);
}

/// The whole practice flight and a few houses past it, as a newcomer who
/// holds the first turn and then learns to tap.
#[test]
#[ignore]
fn practice_flight() {
    run("practice:3", PRACTICE);
}

/// A full Christmas Eve to sunrise, flown and walked by ear.
#[test]
#[ignore]
fn christmas_eve() {
    run("eve:7", EVE);
}

/// Endless till the hearts run out, with a newcomer's 0.6 s freeze.
#[test]
#[ignore]
fn endless() {
    run("endless:11", ENDLESS);
}

const FIRST_LAUNCH: &str = r#"say Fresh title: cursor position, then Christmas Eve anyway
wait 2
press Up
wait 1.5
press Up
wait 1.5
press Return
wait 16
press Down
wait 11
press Down
wait 14
press Up
wait 14
press Down
wait 14
press Down
wait 9
press Down
wait 12
press Down
wait 12
press Down
wait 12
press Down
wait 10
say Idle on the first Christmas Eve
wait 40
press Escape
wait 2
press Down
wait 2
press Return
wait 4
press Escape
wait 2
press Down
wait 2
press Down
wait 2
press Return
wait 3
press Return
wait 3
"#;

const PRACTICE: &str = r#"say PRACTICE HOUSE 1
look 2
wait 3
hold Right
until dead ahead ; 8
let Right
night 1500 8
"#;

const EVE: &str = r#"freezelag 0.5
look 3
wait 2
night 420 40
"#;

const ENDLESS: &str = r#"freezelag 0.6
look 3
wait 2
night 1800 40
"#;

/// Any script: NEWCOMER_START and NEWCOMER_SCRIPT, as described at the top.
#[test]
#[ignore]
fn play() {
    let start = std::env::var("NEWCOMER_START").unwrap_or_else(|_| "title".into());
    let path = std::env::var("NEWCOMER_SCRIPT").expect("NEWCOMER_SCRIPT=path to a script");
    let script = std::fs::read_to_string(&path).expect("the script");
    let mut s = Session::new(&start);
    s.run(&script);
}
