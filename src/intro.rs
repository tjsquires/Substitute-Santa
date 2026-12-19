//! Santa's hiring text, a line at a time.

use hearken::{Ctx, InputEvent, Key, State};

use crate::{nav_name, words, Act, ChristmasGame, Mode, Nav, Play};

pub struct Intro {
    line: usize,
    /// The night to start afterward, or None to go back to the title.
    then: Option<Mode>,
}

impl Intro {
    pub fn new(then: Option<Mode>) -> Intro {
        Intro { line: 0, then }
    }

    fn say_line(&self, ctx: &mut Ctx<ChristmasGame>) {
        let mut s = words::INTRO[self.line].to_string();
        if self.line == 0 {
            s.push_str(&format!(" {} the whole thing.", Self::keys(ctx)));
        }
        ctx.say(s);
    }

    /// "Down arrow or Enter reads the next line, ... Escape skips"
    fn keys(ctx: &Ctx<ChristmasGame>) -> String {
        format!(
            "{} or {} reads the next line, and {} goes back one. {} skips",
            words::cap(&nav_name(ctx, Nav::Down)),
            nav_name(ctx, Nav::Choose),
            nav_name(ctx, Nav::Up),
            words::cap(&nav_name(ctx, Nav::Back))
        )
    }

    fn finish(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        if !ctx.settings.game.heard_intro {
            ctx.settings.game.heard_intro = true;
            ctx.save_settings();
        }
        match self.then {
            Some(mode) => ctx.replace(Play::new(mode)),
            None => ctx.pop(),
        }
    }
}

impl State<ChristmasGame> for Intro {
    fn name(&self) -> &'static str {
        "intro"
    }

    fn enter(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        ctx.audio.play("sfx/text", hearken::Bus::UI);
        self.say_line(ctx);
    }

    fn handle_input(&mut self, ctx: &mut Ctx<ChristmasGame>, event: &InputEvent) {
        if event.is_repeat() {
            return;
        }
        if crate::music_keys(ctx, event) {
            return;
        }
        let act = ctx.action_for(event);
        let next = matches!(event.pressed(), Some(Key::Return | Key::Space | Key::Down))
            || matches!(act, Some(Act::Action | Act::Down));
        let back = event.pressed() == Some(Key::Up) || act == Some(Act::Up);
        if event.pressed() == Some(Key::Escape) {
            self.finish(ctx);
        } else if back {
            self.line = self.line.saturating_sub(1);
            self.say_line(ctx);
        } else if next {
            self.line += 1;
            if self.line >= words::INTRO.len() {
                self.finish(ctx);
            } else {
                self.say_line(ctx);
            }
        }
    }

    fn lines(&self, _ctx: &Ctx<ChristmasGame>) -> Vec<String> {
        vec![words::INTRO[self.line.min(words::INTRO.len() - 1)].to_string()]
    }

    fn help(&self, ctx: &Ctx<ChristmasGame>) -> String {
        format!("Santa's text. {} the rest.", Self::keys(ctx))
    }
}
