//! The pause menu, with the help that reads line by line.

use hearken::menu::{menu_enter, menu_input, Menu, MenuCore, MenuItem};
use hearken::screens::{ConfirmOption, ConfirmScreen, SettingsScreen};
use hearken::{platform, Ctx, InputEvent};

use crate::helpdoc::HelpReader;
use crate::{ChristmasGame, Title, HELP};

pub struct Pause {
    menu: MenuCore<Self, ChristmasGame>,
    /// The help section the Help row opens at, or None for the top.
    help_section: Option<&'static str>,
}

impl Pause {
    pub fn new() -> Pause {
        Pause {
            menu: MenuCore::new("Paused"),
            help_section: None,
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

    fn handle_input(&mut self, ctx: &mut Ctx<ChristmasGame>, event: &InputEvent) {
        crate::note_input(ctx, event);
        menu_input(self, ctx, event);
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
            MenuItem::new("Return to the title", |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| {
                let yes = ConfirmOption::new("Yes", |ctx: &mut Ctx<ChristmasGame>| ctx.reset_to(Title::new()));
                ask(ctx, "Leave this night? Your score so far won't count.", yes)
            })
            .help("Call it a night and head back to the title. You lose this run, so it asks you first."),
        ];
        if !platform::MOBILE {
            items.push(
                MenuItem::new("Quit", |_s: &mut Self, ctx: &mut Ctx<ChristmasGame>| {
                    let yes = ConfirmOption::new("Yes", |_: &mut Ctx<ChristmasGame>| {}).ends_game();
                    ask(ctx, "Quit the game? Your score so far won't count.", yes)
                })
                .help("Close the game. Santa will understand. You lose this run, so it asks you first."),
            );
        }
        items
    }
}

/// Yes or no, before the night's gone. It starts on No, so a second press by
/// accident keeps it.
fn ask(ctx: &mut Ctx<ChristmasGame>, question: &str, yes: ConfirmOption<ChristmasGame>) {
    ctx.push(ConfirmScreen::with_options(question, vec![yes, ConfirmOption::close("No")]).focus_cancel())
}
