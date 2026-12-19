//! A practice lesson: the game holds still and goes quiet underneath while
//! Santa explains something, a line at a time, like one of his texts.

use hearken::{Bus, Ctx, InputEvent, Key, State};

use crate::words::cap;
use crate::{nav_name, Act, ChristmasGame, Nav};

/// How far the game underneath drops while a lesson's up.
const DUCK: f32 = 0.3;
const BUSES: [Bus; 2] = [Bus::EFFECTS, Bus::AMBIENCE];

pub struct Lesson {
    lines: Vec<String>,
    line: usize,
    /// The bus volumes to put back after.
    saved: Vec<(Bus, f32)>,
}

impl Lesson {
    pub fn new(lines: Vec<String>) -> Lesson {
        Lesson { lines, line: 0, saved: Vec::new() }
    }

    fn say_line(&self, ctx: &mut Ctx<ChristmasGame>) {
        let mut s = self.lines[self.line].clone();
        let go = crate::control_name(ctx, Act::Action);
        if self.line + 1 < self.lines.len() {
            if self.line == 0 {
                s.push_str(&format!(" {} for more.", cap(&nav_name(ctx, Nav::Down))));
            }
        } else {
            s.push_str(&format!(" Press {go} to keep going."));
        }
        ctx.say(s);
    }
}

impl State<ChristmasGame> for Lesson {
    fn name(&self) -> &'static str {
        "lesson"
    }

    fn enter(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        for bus in BUSES {
            let v = ctx.audio.bus_volume(bus);
            self.saved.push((bus, v));
            ctx.audio.set_bus_volume(bus, v * DUCK);
        }
        ctx.audio.play("sfx/text", Bus::UI);
        self.say_line(ctx);
    }

    fn exit(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        for (bus, v) in self.saved.drain(..) {
            ctx.audio.set_bus_volume(bus, v);
        }
    }

    fn handle_input(&mut self, ctx: &mut Ctx<ChristmasGame>, event: &InputEvent) {
        if event.is_repeat() {
            return;
        }
        if crate::music_keys(ctx, event) {
            return;
        }
        let act = ctx.action_for(event);
        let key = event.pressed();
        if key == Some(Key::Escape) {
            ctx.pop();
        } else if key == Some(Key::Up) || act == Some(Act::Up) {
            self.line = self.line.saturating_sub(1);
            self.say_line(ctx);
        } else if matches!(key, Some(Key::Return | Key::Space)) || act == Some(Act::Action) {
            // The action button gets you back to playing, read or not.
            ctx.pop();
        } else if key == Some(Key::Down) || act == Some(Act::Down) {
            if self.line + 1 < self.lines.len() {
                self.line += 1;
            }
            self.say_line(ctx);
        }
    }

    fn lines(&self, _ctx: &Ctx<ChristmasGame>) -> Vec<String> {
        vec![self.lines[self.line.min(self.lines.len() - 1)].clone()]
    }

    fn help(&self, ctx: &Ctx<ChristmasGame>) -> String {
        format!(
            "Santa's talking, so the game waits for him. {} reads the next line, and {} goes back one. {} gets you back to playing.",
            cap(&nav_name(ctx, Nav::Down)),
            nav_name(ctx, Nav::Up),
            cap(&crate::control_name(ctx, Act::Action))
        )
    }
}
