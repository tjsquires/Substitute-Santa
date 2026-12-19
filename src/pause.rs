//! The pause menu, with the help that reads line by line.

use hearken::menu::{menu_enter, menu_input, Menu, MenuCore, MenuItem};
use hearken::screens::SettingsScreen;
use hearken::{platform, Ctx, InputEvent};

use crate::helpdoc::HelpReader;
use crate::{ChristmasGame, Title, HELP};

/// How long a first press on "Return to the title" waits for the second.
const CONFIRM_SECONDS: f64 = 4.0;

pub struct Pause {
    menu: MenuCore<Self, ChristmasGame>,
    /// The help section the Help row opens at, or None for the top.
    help_section: Option<&'static str>,
    /// Seconds left to press "Return to the title" again and really leave.
    leaving: f64,
}

impl Pause {
    pub fn new() -> Pause {
        Pause {
            menu: MenuCore::new("Paused"),
            help_section: None,
            leaving: 0.0,
        }
    }

    /// A pause whose Help row opens at the section whose heading contains
    /// `section`, so the help starts where you are in the night.
    pub fn with_help(section: &'static str) -> Pause {
        Pause {
            help_section: Some(section),
            ..Pause::new()
        }
    }
}

impl Default for Pause {
    fn default() -> Self {
        Self::new()
    }
}

impl Menu for Pause {
    type Game = ChristmasGame;

    fn name(&self) -> &'static str {
        "pause"
    }

    /// Everything holds still while you're paused.
    fn enter(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        ctx.audio.pause_all();
        ctx.pause_event_speech();
        menu_enter(self, ctx);
    }

    fn exit(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        ctx.audio.resume_all();
        ctx.resume_event_speech();
    }

    fn menu(&self) -> &MenuCore<Self, ChristmasGame> {
        &self.menu
    }

    fn menu_mut(&mut self) -> &mut MenuCore<Self, ChristmasGame> {
        &mut self.menu
    }

    /// Moving off "Return to the title" calls off the leaving.
    fn handle_input(&mut self, ctx: &mut Ctx<ChristmasGame>, event: &InputEvent) {
        crate::note_input(ctx, event);
        let before = self.menu.index;
        menu_input(self, ctx, event);
        if self.menu.index != before {
            self.leaving = 0.0;
        }
    }

    fn update(&mut self, _ctx: &mut Ctx<ChristmasGame>, dt: f64) {
        self.leaving = (self.leaving - dt).max(0.0);
    }

    fn build_items(&mut self, _ctx: &mut Ctx<ChristmasGame>) -> Vec<MenuItem<Self, ChristmasGame>> {
        let mut items = vec![
            MenuItem::new("Resume", |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| ctx.pop())
                .help("Back to the night."),
            MenuItem::new("Help", |s: &mut Self, ctx: &mut Ctx<ChristmasGame>| {
                let help = match s.help_section {
                    Some(section) => HelpReader::at_section(HELP, section),
                    None => HelpReader::new(HELP),
                };
                ctx.push(help)
            })
            .help("How to play, one line at a time."),
            MenuItem::new("Settings", |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| {
                ctx.push(SettingsScreen::<ChristmasGame>::new())
            })
            .help("Speech, volume, your keys and your controller."),
            MenuItem::new("Return to the title", |s: &mut Self, ctx: &mut Ctx<ChristmasGame>| {
                if s.leaving > 0.0 {
                    ctx.reset_to(Title::new());
                } else {
                    s.leaving = CONFIRM_SECONDS;
                    ctx.say("Leave this night? Your score so far won't count. Press it again if you're sure.");
                }
            })
            .help("Call it a night and head back to the title. You lose this run, so it takes two presses."),
        ];
        if !platform::MOBILE {
            items.push(
                MenuItem::new("Quit", |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| ctx.quit())
                    .help("Close the game. Santa will understand."),
            );
        }
        items
    }
}
