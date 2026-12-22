//! Substitute Santa: Santa's on vacation and you're delivering.

mod helpdoc;
pub mod hrtf;
mod house;
mod intro;
mod learn_sounds;
pub mod lesson;
pub mod keyhook;
mod pause;
pub mod play;
mod results;
pub mod rng;
pub mod run;
pub mod sky;
mod sound;
mod title;
pub mod words;

use hearken::{Action, Chord, ControllerButton, Gesture, Key, PadChord, SoundConfig, SpatialConfig};
use serde::{Deserialize, Serialize};

pub use intro::Intro;
pub use play::Play;
pub use results::Results;
pub use run::Mode;
pub use title::Title;

/// The game's name, in one place.
pub const NAME: &str = "Substitute Santa";

/// The help document, compiled in.
pub const HELP: &str = include_str!("../help.md");

pub struct ChristmasGame;

/// What the game saves of its own: best scores.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Saved {
    #[serde(default)]
    pub best_eve: u32,
    #[serde(default)]
    pub best_endless: u32,
    #[serde(default)]
    pub heard_intro: bool,
    /// Finished Practice Mode once: the title stops starting on it.
    #[serde(default)]
    pub practiced: bool,
}

impl hearken::Game for ChristmasGame {
    const TITLE: &'static str = NAME;
    const DATA_DIR: &'static str = "SubstituteSanta";
    const ENV_PREFIX: &'static str = "SANTA";
    type Event = ();
    type Data = ();
    type Settings = Saved;
    type Action = Act;
    type Category = hearken::NoCategory;

    fn sound() -> SoundConfig {
        SoundConfig {
            // Sky distances: a plane 80 m off is clear; the house interior
            // is scaled up (play.rs's ROOM_SCALE) so a room still has space in it.
            spatial: SpatialConfig {
                min_distance: 14.0,
                max_distance: 400.0,
                rolloff: 0.3,
                // Behind you is clearly duller, so ahead and behind don't
                // sound the same.
                behind_lowpass_hz: 900.0,
                behind_gain: 0.8,
                ..SpatialConfig::default()
            },
            ..SoundConfig::default()
        }
    }

    /// Real 3D for positioned sounds through OpenAL Soft, as Pick Me Up does;
    /// without it, Hearken's own panning.
    fn audio_backend() -> Option<Result<Box<dyn hearken::audio::Backend>, String>> {
        Some(hrtf::HrtfBackend::open().map(|b| Box::new(b) as Box<dyn hearken::audio::Backend>))
    }

    /// Released copies check this repo's GitHub releases for updates.
    fn updates() -> Option<hearken::UpdateConfig> {
        hearken::UpdateConfig::github(NAME, "tjsquires", "Substitute-Santa")
    }

    fn builtin_clips() -> Option<Box<dyn hearken::ClipSource>> {
        Some(Box::new(sound::clips()))
    }

    /// A 3D sound switch after the volumes. See src/hrtf.rs: it's mostly for
    /// someone whose PC crashes in OpenAL, and the game also flips it by itself.
    fn settings_rows(
        _ctx: &hearken::Ctx<Self>,
        mut rows: Vec<hearken::screens::SettingsRow<Self>>,
    ) -> Vec<hearken::screens::SettingsRow<Self>> {
        use hearken::menu::{Label, Menu, MenuItem};
        use hearken::screens::{SettingsRow, SettingsScreen};
        type S = SettingsScreen<ChristmasGame>;
        type C = hearken::Ctx<ChristmasGame>;
        fn flip(s: &mut S, ctx: &mut C) {
            hrtf::set_three_d(!hrtf::three_d_wanted());
            s.refresh(ctx, true);
            s.speak_current(ctx);
        }
        let row = SettingsRow::new(
            "3d_sound",
            MenuItem::new(
                Label::dynamic(|_s: &S, _ctx: &C| three_d_label()),
                |s: &mut S, ctx: &mut C| flip(s, ctx),
            )
            .help(
                "Real 3D sound on headphones, so stuff sounds like it's really above you, behind you or down \
                 below. If the game keeps crashing when it starts, try turning this off. Enter, Left or Right \
                 changes it, and it kicks in the next time you start the game.",
            )
            .adjustable(|s: &mut S, ctx: &mut C, _delta| flip(s, ctx)),
        )
        .in_category(hearken::screens::settings::categories::SOUND);
        let at = rows.iter().rposition(|r| r.id.starts_with("volume.")).map_or(rows.len(), |i| i + 1);
        rows.insert(at, row);
        rows
    }
}

/// The 3D sound row's words.
fn three_d_label() -> String {
    let on = hrtf::three_d_wanted();
    let mut s = format!("3D sound: {}", if on { "on" } else { "off" });
    if hrtf::three_d_changed() {
        s.push_str(", starting next time you open the game");
    }
    s
}

/// The controls the player can move to other keys and buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    Left,
    Right,
    Up,
    Down,
    Boost,
    Brake,
    Action,
    MusicUp,
    MusicDown,
}

impl Action for Act {
    fn all() -> &'static [Self] {
        use Act::*;
        &[Left, Right, Up, Down, Boost, Brake, Action, MusicUp, MusicDown]
    }

    fn id(self) -> &'static str {
        match self {
            Act::Left => "left",
            Act::Right => "right",
            Act::Up => "up",
            Act::Down => "down",
            Act::Boost => "boost",
            Act::Brake => "brake",
            Act::Action => "action",
            Act::MusicUp => "music_up",
            Act::MusicDown => "music_down",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Act::Left => "Turn or walk left",
            Act::Right => "Turn or walk right",
            Act::Up => "Climb or walk forward",
            Act::Down => "Dive or walk back",
            Act::Boost => "Boost",
            Act::Brake => "Brake",
            Act::Action => "Action",
            Act::MusicUp => "Music louder",
            Act::MusicDown => "Music quieter",
        }
    }

    fn default_keys(self) -> &'static [Chord] {
        match self {
            Act::Left => const { &[Chord::plain(Key::Left), Chord::plain(Key::A)] },
            Act::Right => const { &[Chord::plain(Key::Right), Chord::plain(Key::D)] },
            Act::Up => const { &[Chord::plain(Key::Up), Chord::plain(Key::W)] },
            Act::Down => const { &[Chord::plain(Key::Down), Chord::plain(Key::S)] },
            Act::Boost => const { &[Chord::plain(Key::LShift), Chord::plain(Key::RShift)] },
            Act::Brake => const { &[Chord::plain(Key::Z)] },
            Act::Action => const { &[Chord::plain(Key::Space)] },
            Act::MusicUp => const { &[Chord::plain(Key::PageUp)] },
            Act::MusicDown => const { &[Chord::plain(Key::PageDown)] },
        }
    }

    fn default_pad(self) -> &'static [PadChord] {
        use ControllerButton as B;
        match self {
            Act::Left => const { &[PadChord::plain(B::LeftStickLeft), PadChord::plain(B::DPadLeft)] },
            Act::Right => const { &[PadChord::plain(B::LeftStickRight), PadChord::plain(B::DPadRight)] },
            Act::Up => const { &[PadChord::plain(B::LeftStickUp), PadChord::plain(B::DPadUp)] },
            Act::Down => const { &[PadChord::plain(B::LeftStickDown), PadChord::plain(B::DPadDown)] },
            Act::Boost => const { &[PadChord::plain(B::RightTrigger)] },
            Act::Brake => const { &[PadChord::plain(B::LeftTrigger)] },
            Act::Action => const { &[PadChord::plain(B::A)] },
            Act::MusicUp | Act::MusicDown => &[],
        }
    }

    fn default_gestures(self) -> &'static [Gesture] {
        match self {
            Act::Left => &[Gesture::HOLD_LEFT],
            Act::Right => &[Gesture::HOLD_RIGHT],
            Act::Up => &[Gesture::HOLD_UP],
            Act::Down => &[Gesture::HOLD_DOWN],
            Act::Boost => &[],
            Act::Brake => &[],
            Act::Action => &[Gesture::DOUBLE_TAP],
            Act::MusicUp | Act::MusicDown => &[],
        }
    }
}

thread_local! {
    /// Whether the last real game input came from the controller.
    static ON_PAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Remembers which of the two you're playing on, from a screen's input.
/// Hearken flips to the keyboard on any key at all, and people hush their
/// screen reader with Control or Shift with a controller in their hands, so
/// only a key that does something in the game counts here.
pub fn note_input(ctx: &hearken::Ctx<ChristmasGame>, event: &hearken::InputEvent) {
    use hearken::InputEvent as E;
    match event {
        E::ControllerButtonDown { .. } => ON_PAD.set(true),
        E::KeyDown { key, .. } => {
            let hush = matches!(key, Key::LShift | Key::RShift | Key::LCtrl | Key::RCtrl | Key::LAlt | Key::RAlt);
            let menu = matches!(
                key,
                Key::Up | Key::Down | Key::Left | Key::Right | Key::Return | Key::Space | Key::Escape | Key::Home | Key::End
            );
            if !hush && (menu || ctx.action_for(event).is_some()) {
                ON_PAD.set(false);
            }
        }
        _ => {}
    }
}

/// Whether hints should talk about the controller.
pub fn on_pad(ctx: &hearken::Ctx<ChristmasGame>) -> bool {
    ctx.controller.active() && ON_PAD.get()
}

/// A pad control's name on the pad you're holding: Hearken says "the A
/// button" for every pad, but a DualSense has a cross there, and players
/// call it X.
fn pad_name(ctx: &hearken::Ctx<ChristmasGame>, name: &str) -> String {
    if playstation(ctx.controller.name()) { playstation_names(name) } else { name.to_string() }
}

/// A control as a hint names it.
pub fn control_name(ctx: &hearken::Ctx<ChristmasGame>, action: Act) -> String {
    if ctx.uses_touch() {
        ctx.control_name(action)
    } else if on_pad(ctx) && !ctx.bindings.pad_chords(action).is_empty() {
        pad_name(ctx, &ctx.bindings.pad_spoken(action))
    } else {
        ctx.bindings.spoken(action)
    }
}

/// The keys that work menus and readers, as a hint names them.
#[derive(Clone, Copy)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    Choose,
    Back,
    Pause,
    Help,
}

pub fn nav_name(ctx: &hearken::Ctx<ChristmasGame>, nav: Nav) -> String {
    let (key, pad) = match nav {
        Nav::Up => ("up arrow", "D-pad up"),
        Nav::Down => ("down arrow", "D-pad down"),
        Nav::Left => ("left arrow", "D-pad left"),
        Nav::Right => ("right arrow", "D-pad right"),
        Nav::Choose => ("Enter", "the A button"),
        Nav::Back => ("Escape", "the B button"),
        Nav::Pause => ("Escape", "the Start button"),
        Nav::Help => ("F1", "the Back button"),
    };
    if on_pad(ctx) { pad_name(ctx, pad) } else { key.to_string() }
}

fn playstation(pad: &str) -> bool {
    let p = pad.to_ascii_lowercase();
    ["ps3", "ps4", "ps5", "dualsense", "dualshock", "playstation", "sony"]
        .iter()
        .any(|k| p.contains(k))
}

/// Xbox names to PlayStation ones. A goes through a marker so the new
/// "X" isn't then renamed square.
pub fn playstation_names(name: &str) -> String {
    let swaps = [
        ("the A button", "\u{1}"),
        ("the B button", "the circle button"),
        ("the X button", "the square button"),
        ("the Y button", "the triangle button"),
        ("the left trigger", "L2"),
        ("the right trigger", "R2"),
        ("the left bumper", "L1"),
        ("the right bumper", "R1"),
        ("right bumper plus", "R1 plus"),
        ("Start", "Options"),
        ("Back", "Create"),
    ];
    let mut s = name.to_string();
    for (from, to) in swaps {
        s = s.replace(from, to);
    }
    s.replace('\u{1}', "the X button")
}

/// Page Up and Page Down: the music up or down a notch, saved at once.
/// True when the event was one of them. Every screen asks this first, so it
/// also keeps track of what you're playing on.
pub fn music_keys(ctx: &mut hearken::Ctx<ChristmasGame>, event: &hearken::InputEvent) -> bool {
    note_input(ctx, event);
    let step: i32 = match ctx.action_for(event) {
        Some(Act::MusicUp) => 10,
        Some(Act::MusicDown) => -10,
        _ => return false,
    };
    let bus = hearken::Bus::MUSIC;
    let next = (ctx.volume_percent(bus) as i32 + step).clamp(0, 100) as u8;
    ctx.settings.audio.set_volume(bus, next);
    ctx.audio.set_bus_volume(bus, next as f32 / 100.0);
    ctx.save_settings();
    ctx.say(format!("Music {next} percent."));
    true
}
