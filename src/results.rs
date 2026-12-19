//! The end of the night: the score, the best, and what Santa thinks.

use hearken::{Ctx, InputEvent, Key, State};

use crate::{nav_name, words, Act, ChristmasGame, Mode, Nav, Play, Title};

/// How long the keys that leave this screen are ignored, so a key still
/// held from the night doesn't skip past your score.
const SETTLE_SECONDS: f64 = 2.0;

pub struct Results {
    mode: Mode,
    score: u32,
    delivered: u32,
    out_of_hearts: bool,
    best: bool,
    summary: String,
    /// Seconds since the screen opened.
    open_for: f64,
    best_streak: u32,
}

impl Results {
    pub fn new(mode: Mode, score: u32, delivered: u32, out_of_hearts: bool) -> Results {
        Results {
            mode,
            score,
            delivered,
            out_of_hearts,
            best: false,
            summary: String::new(),
            open_for: 0.0,
            best_streak: 0,
        }
    }

    pub fn with_streak(mut self, best: u32) -> Results {
        self.best_streak = best;
        self
    }

    /// The summary with what the keys do.
    fn full(&self, ctx: &Ctx<ChristmasGame>) -> String {
        format!(
            "{} {} plays {} again. {} goes back to the title.",
            self.summary,
            words::cap(&nav_name(ctx, Nav::Choose)),
            self.mode.name(),
            words::cap(&nav_name(ctx, Nav::Back))
        )
    }
}

impl State<ChristmasGame> for Results {
    fn name(&self) -> &'static str {
        "results"
    }

    fn enter(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        let g = &mut ctx.settings.game;
        let best = match self.mode {
            Mode::Eve => Some(&mut g.best_eve),
            Mode::Endless => Some(&mut g.best_endless),
            Mode::Practice => None,
        };
        if let Some(best) = best {
            if self.score > *best {
                *best = self.score;
                self.best = self.score > 0;
                ctx.save_settings();
            }
        }
        let presents = if self.delivered == 1 { "present" } else { "presents" };
        let how = if self.out_of_hearts { "Out of hearts." } else { "Sunrise." };
        let best = if self.best { " That's a new best!" } else { "" };
        let streak = if self.best_streak >= 3 {
            format!(" Best streak, {} houses in a row.", self.best_streak)
        } else {
            String::new()
        };
        self.summary = format!(
            "{how} {} {presents} delivered, {} points.{streak}{best} {}",
            self.delivered,
            self.score,
            words::santa_reaction(self.delivered, self.out_of_hearts)
        );
        ctx.audio.play("sfx/score", hearken::Bus::UI);
        ctx.audio.play_music(Some("music/results"), true);
        // Queued, so whatever the night said last (the sunrise, the last
        // heart) gets finished first.
        let line = self.full(ctx);
        ctx.say_queued(line);
    }

    fn update(&mut self, _ctx: &mut Ctx<ChristmasGame>, dt: f64) {
        self.open_for += dt;
    }

    fn handle_input(&mut self, ctx: &mut Ctx<ChristmasGame>, event: &InputEvent) {
        if event.is_repeat() {
            return;
        }
        if crate::music_keys(ctx, event) {
            return;
        }
        let act = ctx.action_for(event);
        if event.pressed() == Some(Key::Down)
            || event.pressed() == Some(Key::Up)
            || matches!(act, Some(Act::Up | Act::Down))
        {
            let s = self.full(ctx);
            ctx.say(s);
            return;
        }
        let settled = self.open_for >= SETTLE_SECONDS;
        if event.pressed() == Some(Key::Escape) {
            if settled {
                ctx.reset_to(Title::new());
            }
        } else if (event.pressed() == Some(Key::Return) || act == Some(Act::Action))
            && settled {
                ctx.replace(Play::new(self.mode));
            }
    }

    fn lines(&self, _ctx: &Ctx<ChristmasGame>) -> Vec<String> {
        vec![self.summary.clone()]
    }

    fn help(&self, ctx: &Ctx<ChristmasGame>) -> String {
        format!("{} {} reads this again.", self.full(ctx), words::cap(&nav_name(ctx, Nav::Down)))
    }
}
