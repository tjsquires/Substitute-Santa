use hearken::menu::{menu_input, Menu, MenuCore, MenuItem};
use hearken::screens::SettingsScreen;
use hearken::{platform, Ctx, InputEvent, UiSound};

use crate::{ChristmasGame, Intro, Mode, Play, HELP, NAME};

pub struct Title {
    menu: MenuCore<Self, ChristmasGame>,
}

impl Title {
    pub fn new() -> Self {
        Title {
            menu: MenuCore::new(NAME),
        }
    }
}

impl Default for Title {
    fn default() -> Self {
        Self::new()
    }
}

const PRACTICE: &str = "Practice Mode";

/// Start a night, with Santa's hiring message the first time.
fn start(ctx: &mut Ctx<ChristmasGame>, mode: Mode) {
    if ctx.settings.game.heard_intro {
        ctx.push(Play::new(mode));
    } else {
        ctx.push(Intro::new(Some(mode)));
    }
}

impl Menu for Title {
    type Game = ChristmasGame;

    fn name(&self) -> &'static str {
        "title"
    }

    /// Like every menu, but someone who hasn't flown Practice yet starts
    /// on it. The rows stay in the same order.
    fn enter(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        self.refresh(ctx, false);
        if !ctx.settings.game.practiced {
            let practice = self
                .menu
                .items
                .iter()
                .position(|item| item.text(self, ctx) == PRACTICE);
            if let Some(i) = practice {
                self.menu.index = i;
            }
        }
        // The very first launch: Santa's text before anything else. The
        // menu speaks up when it's done.
        if !ctx.settings.game.heard_intro {
            ctx.push(Intro::new(None));
            return;
        }
        ctx.play_ui(UiSound::Open);
        self.announce(ctx);
    }

    fn menu(&self) -> &MenuCore<Self, ChristmasGame> {
        &self.menu
    }

    fn menu_mut(&mut self) -> &mut MenuCore<Self, ChristmasGame> {
        &mut self.menu
    }

    fn build_items(&mut self, _ctx: &mut Ctx<ChristmasGame>) -> Vec<MenuItem<Self, ChristmasGame>> {
        let mut items = vec![
            MenuItem::new("Timed mode", |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| {
                start(ctx, Mode::Eve)
            })
            .help(format!("You get {} minutes to deliver as many presents as you can!", crate::words::number_word((crate::run::NIGHT_SECONDS / 60.0).round() as u32))),
            MenuItem::new("Endless Mode", |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| {
                start(ctx, Mode::Endless)
            })
            .help("Keep delivering till your hearts run out. Every house gets a little harder!"),
            MenuItem::new(PRACTICE, |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| {
                ctx.push(Play::new(Mode::Practice))
            })
            .help("Santa's fancy sleigh simulator. No clock, no hearts to lose, and he talks you through the whole thing."),
            MenuItem::new("Learn game sounds", |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| {
                ctx.push(crate::learn_sounds::LearnSounds::new())
            })
            .help("Play the game's sounds and find out what they mean. It's a good way to meet the geese while they can't get to you."),
            MenuItem::new("Best scores", |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| {
                let g = &ctx.settings.game;
                let line = format!(
                    "Your best Timed mode run is {} points. Your best Endless run is {} points.",
                    g.best_eve, g.best_endless
                );
                ctx.say(line);
            })
            .help("Your high scores. Go on, brag a little."),
            MenuItem::new("Santa's message", |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| {
                ctx.push(Intro::new(None))
            })
            .help("Hear Santa's text again. You know, the one that got you into this."),
            MenuItem::new("Settings", |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| {
                ctx.push(SettingsScreen::<ChristmasGame>::new())
            })
            .help("Speech, volume, your keys and your controller."),
            MenuItem::new("Help", |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| {
                ctx.push(crate::helpdoc::HelpReader::new(HELP))
            })
            .help("How to play. The game's manual."),
        ];
        if !platform::MOBILE {
            items.push(
                MenuItem::new("Quit", |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| ctx.quit())
                    .help("Close the game. Santa will understand."),
            );
        }
        items
    }

    /// Page Up and Page Down are the music here too, not ten rows at a time.
    fn handle_input(&mut self, ctx: &mut Ctx<ChristmasGame>, event: &InputEvent) {
        if !crate::music_keys(ctx, event) {
            menu_input(self, ctx, event);
        }
    }

    /// The title tune, started whenever the title is on top.
    fn update(&mut self, ctx: &mut Ctx<ChristmasGame>, _dt: f64) {
        ctx.audio.play_music(Some("music/title"), true);
        // The sound opens on its own thread, so this can turn up a moment late.
        if crate::hrtf::TURNED_OFF_AFTER_CRASH.swap(false, std::sync::atomic::Ordering::Relaxed) {
            ctx.say_queued(crate::words::THREE_D_OFF_AFTER_CRASH);
        }
    }

    /// Escape on the title quits, same as Quit.
    fn on_escape(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        if !platform::MOBILE {
            ctx.quit();
        }
    }
}
