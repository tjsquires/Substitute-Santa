//! Learn game sounds: every sound that means something, by group, to hear and
//! have explained. Moving says the name, Enter plays it the way the game does
//! (its pitch, its rhythm), F1 says what it means, and moving on or Escape
//! stops it.

use hearken::audio::{Bus, Sound, Start};
use hearken::menu::{menu_enter, menu_input, Menu, MenuCore, MenuItem};
use hearken::{Ctx, InputEvent};

use crate::play::EASY;
use crate::{nav_name, words, Act, ChristmasGame, Nav};

/// The title tune under a group's sounds: down here so it isn't on top of them.
const MUSIC_UNDER: f32 = 0.25;
/// How long something takes to close in on you in here.
const SWELL_SECONDS: f64 = 4.0;

/// One sound in a demo: what, when (seconds in), and how.
#[derive(Clone, Copy, Debug)]
struct Cue {
    key: &'static str,
    at: f64,
    pitch: f32,
    volume: f32,
    /// Where a held sound's volume ends up, if it swells.
    up_to: Option<f32>,
    /// Looped this many seconds, or 0 for once.
    hold: f64,
}

impl Cue {
    const fn new(key: &'static str) -> Cue {
        Cue { key, at: 0.0, pitch: 1.0, volume: 1.0, up_to: None, hold: 0.0 }
    }
    const fn at(self, at: f64) -> Cue {
        Cue { at, ..self }
    }
    const fn pitch(self, pitch: f32) -> Cue {
        Cue { pitch, ..self }
    }
    const fn volume(self, volume: f32) -> Cue {
        Cue { volume, ..self }
    }
    const fn up_to(self, up_to: f32) -> Cue {
        Cue { up_to: Some(up_to), ..self }
    }
    const fn hold(self, hold: f64) -> Cue {
        Cue { hold, ..self }
    }
}

struct Entry {
    name: &'static str,
    /// What it tells you, and what to do about it (F1). `{act}` and
    /// `{brake}` become the names of those controls.
    meaning: &'static str,
    cues: fn() -> Vec<Cue>,
}

struct Group {
    name: &'static str,
    entries: &'static [Entry],
}

fn once(key: &'static str) -> Vec<Cue> {
    vec![Cue::new(key)]
}

fn looped(key: &'static str) -> Vec<Cue> {
    vec![Cue::new(key).hold(4.0)]
}

/// Something coming at you: from how it starts out to how loud it gets right
/// up close, then a second of that.
fn closing_in(key: &'static str, from: f32) -> Vec<Cue> {
    vec![Cue::new(key).volume(from).up_to(1.0).hold(SWELL_SECONDS + 1.0)]
}

/// Coming down on a roof: the pings drop and quicken, then chime.
fn pings() -> Vec<Cue> {
    let mut cues = Vec::new();
    let mut t = 0.0;
    for i in 0..9 {
        let above = 45.0 - i as f32 * 5.0;
        cues.push(Cue::new("sfx/alt").pitch(2f32.powf(above / 25.0)).at(t));
        t += 0.55 - i as f64 * 0.035;
    }
    cues.extend((0..4).map(|i| Cue::new("sfx/alt_good").at(t + i as f64 * 0.25)));
    cues
}

/// Sinking toward the trees, the way the flight plays it.
fn trees() -> Vec<Cue> {
    (0..3).map(|i| Cue::new("sfx/trees").at(i as f64 * crate::play::TREES_GAP)).collect()
}

fn bells() -> Vec<Cue> {
    vec![
        Cue::new("sfx/bells").hold(2.5),
        Cue::new("sfx/bells").pitch(2f32.powf(3.0 / 12.0)).at(2.7).hold(2.5),
    ]
}

const GROUPS: &[Group] = &[
    Group {
        name: "Flying and landing",
        entries: &[
            Entry {
                name: "Chimney",
                meaning: "The crackling chimney on the house you're after. Turn until it's in front of you, then keep it there.",
                cues: || looped("sfx/chimney"),
            },
            Entry {
                name: "Height pings",
                meaning: "How high you are over the roof. Higher ping, higher sleigh. Come down until they turn into the chime, and that's the height you land at. If you're facing a star, they're about the star.",
                cues: pings,
            },
            Entry {
                name: "Too close to the trees",
                meaning: "Pine branches whipping at the runners. You're way too low and still going down. Climb! If you keep going, you hit the treetops, and that's a heart.",
                cues: trees,
            },
            Entry {
                name: "Below the roof",
                meaning: "You're in the yard, but you're lower than the roof. Climb before you get there, or you're going into the side of the house.",
                cues: || vec![Cue::new("sfx/low"), Cue::new("sfx/low").at(0.6), Cue::new("sfx/low").at(1.2)],
            },
            Entry {
                name: "In the yard",
                meaning: "You made it to their yard. The reindeer slow down here, so get lined up.",
                cues: || once("sfx/yard"),
            },
            Entry {
                name: "Gust of wind",
                meaning: "Wind shoving you sideways on your way in. You hear it on the side it's coming from. Turn back toward the chimney.",
                cues: || once("sfx/gust"),
            },
            Entry {
                name: "Soft landing",
                meaning: "The sparkle. You came in nice and slow, and that's bonus points.",
                cues: || once("sfx/soft_land"),
            },
            Entry {
                name: "Hard landing",
                meaning: "Kind of a clunk. You're down, but there's no bonus. Hold {brake} the whole way in next time, and don't let go till you're down.",
                cues: || once("sfx/thud"),
            },
            Entry {
                name: "Bouncing off the roof",
                meaning: "You came in too fast. It doesn't cost a heart, you just have to come around and try it again slower.",
                cues: || once("sfx/bounce"),
            },
        ],
    },
    Group {
        name: "Trouble in the sky",
        entries: &[
            Entry {
                name: "Plane",
                meaning: "A plane headed your way. It gets louder as it closes in. Climb or dive out of its way.",
                cues: || closing_in("sfx/plane", EASY),
            },
            Entry {
                name: "Geese",
                meaning: "Angry geese, and they steer right at you. Climb over them or turn away, and if they come after you, boost.",
                cues: || closing_in("sfx/geese", EASY),
            },
            Entry {
                name: "Close one",
                meaning: "Something just went right past you and missed. Breathe.",
                cues: || once("sfx/whoosh"),
            },
            Entry {
                name: "Hit in the air",
                meaning: "A plane, the geese or a drone got you. There goes a heart.",
                cues: || once("sfx/hit"),
            },
            Entry {
                name: "Delivery drone",
                meaning: "A drone going around the roof, right at the height you land at. Turn toward the whine, and when it's right in front of you, press {act}.",
                cues: || vec![Cue::new("sfx/drone").volume(crate::play::DRONE_VOLUME).hold(4.0)],
            },
            Entry {
                name: "Rudolph's nose",
                meaning: "That's the flash you just fired at a drone. It takes a couple of seconds before he can do it again.",
                cues: || once("sfx/flash"),
            },
            Entry {
                name: "Drone going down",
                meaning: "You got it! The roof's all yours.",
                cues: || once("sfx/drone_down"),
            },
            Entry {
                name: "Into the treetops",
                meaning: "You flew right into the trees. That costs a heart, and Comet has to haul you out.",
                cues: || once("sfx/treetops"),
            },
            Entry {
                name: "Into the house",
                meaning: "Bonk. You hit the side of the house, and that's a heart. Come in a little higher.",
                cues: || once("sfx/crash"),
            },
        ],
    },
    Group {
        name: "Stars",
        entries: &[
            Entry {
                name: "A star shows up",
                meaning: "Blink blink. There's a star out there somewhere, between you and the next house.",
                cues: || once("sfx/star_appear"),
            },
            Entry {
                name: "Star",
                meaning: "The star itself, twinkling so you can find it. Turn toward it, and the height pings tell you whether to climb or dive.",
                cues: || looped("sfx/star"),
            },
            Entry {
                name: "Got the star",
                meaning: "You flew right through it. That's more time in Timed mode, or points in Endless.",
                cues: || once("sfx/star_get"),
            },
        ],
    },
    Group {
        name: "In the house",
        entries: &[
            Entry {
                name: "Christmas tree",
                meaning: "The tree, with its lights and that one ornament that won't quit jingling. Presents go here.",
                cues: || looped("sfx/tree"),
            },
            Entry {
                name: "Fireplace",
                meaning: "Your way out. Once the presents are down, walk back to this.",
                cues: || looped("sfx/fire"),
            },
            Entry {
                name: "You're there",
                meaning: "You can reach something. It's the same jingle for the tree, the fireplace, the milk and cookies, and the corners you can hide in.",
                cues: || once("sfx/at_tree"),
            },
            Entry {
                name: "Setting presents out",
                meaning: "Rustling paper, the whole time you're holding the button. Don't let go till the last one lands. And yeah, this counts as moving.",
                cues: || looped("sfx/wrap"),
            },
            Entry {
                name: "Present down",
                meaning: "One present's under the tree. Some houses get two or three.",
                cues: || once("sfx/present"),
            },
            Entry {
                name: "Milk and cookies",
                meaning: "Somebody left you a snack. Eat it and you get a heart back.",
                cues: || looped("sfx/plate"),
            },
            Entry {
                name: "Wall",
                meaning: "You walked into a wall. Happens to everybody.",
                cues: || once("sfx/wall"),
            },
        ],
    },
    Group {
        name: "Trouble in the house",
        entries: &[
            Entry {
                name: "Cat",
                meaning: "A cat, purring on the floor somewhere. He gets a lot louder when you're close. Go around him.",
                cues: || closing_in("sfx/purr", EASY),
            },
            Entry {
                name: "Cat getting up",
                meaning: "That little trill means he's up and moving. Sometimes he's coming after you, so walk away from him. You're faster.",
                cues: || vec![Cue::new("sfx/mrrp").volume(EASY)],
            },
            Entry {
                name: "Cat about to pounce",
                meaning: "The same trill, but low and cross. He's right there. Step away now!",
                cues: || vec![Cue::new("sfx/mrrp").pitch(crate::play::POUNCE_PITCH).volume(crate::play::POUNCE_VOLUME)],
            },
            Entry {
                name: "Cat hissing",
                meaning: "You're walking right at the cat. Stop, and go around him.",
                cues: || once("sfx/hiss"),
            },
            Entry {
                name: "Angry cat",
                meaning: "You stepped on him, or he got you on the ankle. Either way it's a heart.",
                cues: || once("sfx/yowl"),
            },
            Entry {
                name: "Dog growling",
                meaning: "Toss it a treat, quick. That's {act}.",
                cues: || once("sfx/growl"),
            },
            Entry {
                name: "Dog eating a treat",
                meaning: "Crunch crunch. You're friends now, and it'll leave you alone.",
                cues: || once("sfx/treat"),
            },
            Entry {
                name: "Dog barking",
                meaning: "Too slow with the treat. That wakes everybody up, and it costs you a heart.",
                cues: || once("sfx/bark"),
            },
            Entry {
                name: "Footsteps on the stairs",
                meaning: "Somebody's coming down. They get louder the closer they are. Finish up and get out, or get into a corner and don't move.",
                cues: || closing_in("sfx/stairs", crate::play::stairs_volume(0.0)),
            },
            Entry {
                name: "Kid",
                meaning: "A kid's awake at the top of the stairs. Freeze right where you are till they go back to bed.",
                cues: || once("sfx/kid"),
            },
        ],
    },
    Group {
        name: "How you're doing",
        entries: &[
            Entry {
                name: "Sleigh bells",
                meaning: "Your own bells. They get brighter as your streak goes up. You'll hear them with no streak, then with the best one you can get.",
                cues: bells,
            },
            Entry {
                name: "House done",
                meaning: "You finished a house and got your points. This one gets brighter with your streak too.",
                cues: || once("sfx/score"),
            },
            Entry {
                name: "Heart lost",
                meaning: "One heart gone. Run out and the night's over.",
                cues: || once("sfx/heart_lost"),
            },
            Entry {
                name: "Heart back",
                meaning: "You got a heart back. Thank the cookies.",
                cues: || once("sfx/heart_gain"),
            },
            Entry {
                name: "Church bell",
                meaning: "Another hour's gone by in Timed mode. The sun comes up at six, and that's it.",
                cues: || once("sfx/church"),
            },
            Entry {
                name: "Text from Santa",
                meaning: "Your phone buzzing. It's Santa, from the beach, with something very important to say. Or not.",
                cues: || once("sfx/text"),
            },
        ],
    },
];

/// A demo playing: its cues, in time, and the loops stopped when their time's up.
#[derive(Default)]
struct Demo {
    cues: Vec<Cue>,
    next: usize,
    t: f64,
    playing: Vec<(Sound, f64)>,
}

impl Demo {
    fn start(&mut self, ctx: &mut Ctx<ChristmasGame>, entry: &Entry) {
        self.stop(ctx);
        self.cues = (entry.cues)();
        self.update(ctx, 0.0);
    }

    fn update(&mut self, ctx: &mut Ctx<ChristmasGame>, dt: f64) {
        self.t += dt;
        while let Some(c) = self.cues.get(self.next).copied().filter(|c| c.at <= self.t) {
            self.next += 1;
            let start = if c.hold > 0.0 { Start::LOOP } else { Start::ONCE };
            let s = ctx.audio.start_with(c.key, Bus::EFFECTS, start.volume(c.volume).pitch(c.pitch));
            if let Some(v) = c.up_to {
                ctx.audio.set_volume_over(s, v, (SWELL_SECONDS * 1000.0) as u32);
            }
            self.playing.push((s, if c.hold > 0.0 { self.t + c.hold } else { f64::MAX }));
        }
        let t = self.t;
        self.playing.retain(|&(s, until)| {
            if t >= until {
                ctx.audio.stop(s, 200);
                return false;
            }
            ctx.audio.is_playing(s)
        });
    }

    fn stop(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        for (s, _) in self.playing.drain(..) {
            ctx.audio.stop(s, 50);
        }
        self.cues.clear();
        self.next = 0;
        self.t = 0.0;
    }
}

/// The groups.
pub struct LearnSounds {
    menu: MenuCore<Self, ChristmasGame>,
}

impl LearnSounds {
    pub fn new() -> Self {
        LearnSounds { menu: MenuCore::new("Learn game sounds") }
    }
}

impl Menu for LearnSounds {
    type Game = ChristmasGame;

    fn name(&self) -> &'static str {
        "learn sounds"
    }

    fn menu(&self) -> &MenuCore<Self, ChristmasGame> {
        &self.menu
    }

    fn menu_mut(&mut self) -> &mut MenuCore<Self, ChristmasGame> {
        &mut self.menu
    }

    fn handle_input(&mut self, ctx: &mut Ctx<ChristmasGame>, event: &InputEvent) {
        if !crate::music_keys(ctx, event) {
            menu_input(self, ctx, event);
        }
    }

    fn build_items(&mut self, ctx: &mut Ctx<ChristmasGame>) -> Vec<MenuItem<Self, ChristmasGame>> {
        let mut items: Vec<_> = GROUPS
            .iter()
            .map(|g| {
                MenuItem::new(g.name, move |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| ctx.push(LearnGroup::new(g)))
                    .help(format!(
                        "{} sounds in here. {} plays one, and {} tells you what it means.",
                        g.entries.len(),
                        words::cap(&nav_name(ctx, Nav::Choose)),
                        nav_name(ctx, Nav::Help)
                    ))
            })
            .collect();
        items.push(
            MenuItem::new("Back", |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| ctx.pop()).help("Back to the title menu."),
        );
        items
    }
}

/// One group's sounds.
struct LearnGroup {
    menu: MenuCore<Self, ChristmasGame>,
    group: &'static Group,
    demo: Demo,
}

impl LearnGroup {
    fn new(group: &'static Group) -> Self {
        LearnGroup { menu: MenuCore::new(group.name), group, demo: Demo::default() }
    }

    fn music(ctx: &mut Ctx<ChristmasGame>, level: f32) {
        if let Some(m) = ctx.audio.music_sound() {
            ctx.audio.set_volume_over(m, level, 400);
        }
    }
}

impl Menu for LearnGroup {
    type Game = ChristmasGame;

    fn name(&self) -> &'static str {
        "learn sounds group"
    }

    fn enter(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        Self::music(ctx, MUSIC_UNDER);
        menu_enter(self, ctx);
    }

    fn menu(&self) -> &MenuCore<Self, ChristmasGame> {
        &self.menu
    }

    fn menu_mut(&mut self) -> &mut MenuCore<Self, ChristmasGame> {
        &mut self.menu
    }

    fn handle_input(&mut self, ctx: &mut Ctx<ChristmasGame>, event: &InputEvent) {
        if !crate::music_keys(ctx, event) {
            menu_input(self, ctx, event);
        }
    }

    fn build_items(&mut self, ctx: &mut Ctx<ChristmasGame>) -> Vec<MenuItem<Self, ChristmasGame>> {
        let mut items: Vec<_> = self
            .group
            .entries
            .iter()
            .map(|e| {
                MenuItem::new(e.name, move |s: &mut Self, ctx: &mut Ctx<ChristmasGame>| s.demo.start(ctx, e))
                    .help(
                        e.meaning
                            .replace("{act}", &crate::control_name(ctx, Act::Action))
                            .replace("{brake}", &crate::control_name(ctx, Act::Brake)),
                    )
                    // The sound is the answer, so no click on top of it.
                    .select_sound(None)
            })
            .collect();
        items.push(
            MenuItem::new("Back", |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| ctx.pop()).help("Back to the groups."),
        );
        items
    }

    fn update(&mut self, ctx: &mut Ctx<ChristmasGame>, dt: f64) {
        self.demo.update(ctx, dt);
    }

    /// Moving to another sound stops the one playing.
    fn speak_current(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        self.demo.stop(ctx);
        let text = self.current_text(ctx);
        ctx.say(text);
    }

    fn exit(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        self.demo.stop(ctx);
        Self::music(ctx, 1.0);
    }

    fn cover(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        self.demo.stop(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::SOUNDS;

    /// These explain themselves: your own steps, trips up and down the
    /// chimney, and the quiet air under everything.
    const PLAIN: &[&str] =
        &["amb/wind", "amb/room", "sfx/land", "sfx/takeoff", "sfx/down", "sfx/up", "sfx/step", "sfx/munch"];

    /// A new sound can't be left out of the menu, and the menu can't play
    /// one the game doesn't have.
    #[test]
    fn every_sound_is_in_the_menu_or_explains_itself() {
        let listed: Vec<&str> = GROUPS
            .iter()
            .flat_map(|g| g.entries)
            .flat_map(|e| (e.cues)())
            .map(|c| c.key)
            .collect();
        for key in &listed {
            assert!(SOUNDS.contains(key), "{key} isn't one of the game's sounds");
        }
        for key in SOUNDS {
            assert!(listed.contains(key) != PLAIN.contains(key), "{key} should be in the menu or on the plain list, not both");
        }
    }

    /// What the game turns up as it gets close gets louder in here too, so
    /// you know what close sounds like.
    #[test]
    fn things_that_close_in_get_louder_in_the_menu() {
        for key in ["sfx/plane", "sfx/geese", "sfx/purr", "sfx/stairs"] {
            let cues: Vec<Cue> =
                GROUPS.iter().flat_map(|g| g.entries).flat_map(|e| (e.cues)()).filter(|c| c.key == key).collect();
            assert!(!cues.is_empty() && cues.iter().all(|c| c.up_to == Some(1.0) && c.volume < 0.6), "{key}: {cues:?}");
        }
    }

    #[test]
    fn cues_are_in_order() {
        for e in GROUPS.iter().flat_map(|g| g.entries) {
            let cues = (e.cues)();
            assert!(!cues.is_empty() && cues.windows(2).all(|w| w[0].at <= w[1].at), "{}", e.name);
        }
    }
}
