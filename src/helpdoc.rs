//! The help, read like Driver's Ed: Down reads the next line, Up the one
//! before, Right jumps to the next section, Left back. Escape leaves. Down
//! at the end of a section rolls on into the next one, heading first, and
//! Up at the start of one rolls back into the one before.

use hearken::{Ctx, InputEvent, Key, State};

use crate::ChristmasGame;

pub struct Section {
    pub title: String,
    pub lines: Vec<String>,
}

/// Splits the help on `## ` headings. Each paragraph is a line, and each
/// list item is a line of its own.
pub fn parse(doc: &str) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    let mut para = String::new();
    let flush = |para: &mut String, out: &mut Vec<Section>| {
        if !para.is_empty() {
            if let Some(s) = out.last_mut() {
                s.lines.push(std::mem::take(para));
            }
            para.clear();
        }
    };
    for raw in doc.lines() {
        let line = raw.trim();
        if let Some(title) = line.strip_prefix("## ") {
            flush(&mut para, &mut out);
            out.push(Section {
                title: title.trim().to_string(),
                lines: Vec::new(),
            });
        } else if line.starts_with("# ") {
            continue;
        } else if line.is_empty() {
            flush(&mut para, &mut out);
        } else if let Some(item) = line.strip_prefix("- ") {
            flush(&mut para, &mut out);
            para.push_str(item.trim());
        } else {
            if !para.is_empty() {
                para.push(' ');
            }
            para.push_str(line);
        }
    }
    flush(&mut para, &mut out);
    out.retain(|s| !s.lines.is_empty());
    out
}

pub struct HelpReader {
    sections: Vec<Section>,
    section: usize,
    line: usize,
}

impl HelpReader {
    pub fn new(doc: &str) -> HelpReader {
        HelpReader {
            sections: parse(doc),
            section: 0,
            line: 0,
        }
    }

    /// Opens at the first section whose heading contains `heading`, case
    /// ignored, or at the top when none does.
    pub fn at_section(doc: &str, heading: &str) -> HelpReader {
        let mut reader = HelpReader::new(doc);
        let wanted = heading.to_lowercase();
        reader.section = reader
            .sections
            .iter()
            .position(|s| s.title.to_lowercase().contains(&wanted))
            .unwrap_or(0);
        reader
    }

    fn current(&self) -> &str {
        &self.sections[self.section].lines[self.line]
    }

    fn open_section(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        self.line = 0;
        let s = &self.sections[self.section];
        let line = format!("{}. {}", s.title, s.lines[0]);
        ctx.say(line);
    }

    /// The last line of the section before, with its heading so you know
    /// you crossed back.
    fn back_into_previous(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        self.section -= 1;
        let s = &self.sections[self.section];
        self.line = s.lines.len() - 1;
        let line = format!("{}. {}", s.title, s.lines[self.line]);
        ctx.say(line);
    }
}

impl State<ChristmasGame> for HelpReader {
    fn name(&self) -> &'static str {
        "help"
    }

    fn enter(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        if self.sections.is_empty() {
            ctx.say("There's no help yet. Sorry about that.");
            return;
        }
        self.line = 0;
        let s = &self.sections[self.section];
        let line = format!(
            "Help. Down arrow reads the next line, and up arrow goes back one. Right and left arrows jump between sections. Escape gets you out. {}. {}",
            s.title, s.lines[0]
        );
        ctx.say(line);
    }

    fn resume(&mut self, ctx: &mut Ctx<ChristmasGame>) {
        if !self.sections.is_empty() {
            let line = self.current().to_string();
            ctx.say(line);
        }
    }

    fn handle_input(&mut self, ctx: &mut Ctx<ChristmasGame>, event: &InputEvent) {
        let Some(key) = event.pressed() else { return };
        if key == Key::Escape {
            ctx.pop();
            return;
        }
        if self.sections.is_empty() {
            return;
        }
        let last_section = self.sections.len() - 1;
        let last_line = self.sections[self.section].lines.len() - 1;
        match key {
            Key::Down => {
                if self.line < last_line {
                    self.line += 1;
                    let line = self.current().to_string();
                    ctx.say(line);
                } else if self.section < last_section {
                    self.section += 1;
                    self.open_section(ctx);
                } else {
                    ctx.say("That's the end of the help. You made it! Home goes back to the top, and Escape gets you out.");
                }
            }
            Key::Up => {
                if self.line > 0 {
                    self.line -= 1;
                    let line = self.current().to_string();
                    ctx.say(line);
                } else if self.section > 0 {
                    self.back_into_previous(ctx);
                } else {
                    ctx.say("That's the top of the help. Down arrow reads on.");
                }
            }
            Key::Right | Key::Return => {
                if self.section < last_section {
                    self.section += 1;
                    self.open_section(ctx);
                } else {
                    ctx.say("That's the last section. Escape gets you out.");
                }
            }
            Key::Left => {
                if self.section > 0 {
                    self.section -= 1;
                }
                self.open_section(ctx);
            }
            Key::Home => {
                self.section = 0;
                self.open_section(ctx);
            }
            _ => {}
        }
    }

    fn lines(&self, _ctx: &Ctx<ChristmasGame>) -> Vec<String> {
        if self.sections.is_empty() {
            return Vec::new();
        }
        vec![self.sections[self.section].title.clone(), self.current().to_string()]
    }

    fn help(&self, _ctx: &Ctx<ChristmasGame>) -> String {
        "Down arrow reads the next line, and up arrow goes back one. Right and left arrows jump between sections, and Home goes back to the top. Escape gets you out.".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_help_splits_into_sections_of_lines() {
        let s = parse(crate::HELP);
        assert!(s.len() >= 4);
        assert!(s.iter().all(|s| !s.lines.is_empty()));
        let doc = "# T\n\nintro\n\n## One\n\nA b\nc.\n\n- x\n- y\n\n## Two\n\nz";
        let s = parse(doc);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].lines, ["A b c.", "x", "y"]);
        assert_eq!(s[1].lines, ["z"]);
    }

    #[test]
    fn the_help_opens_at_a_named_section_or_the_top() {
        let doc = "# T\n\n## One\n\na\n\n## Planes and geese\n\nb";
        assert_eq!(HelpReader::at_section(doc, "planes").section, 1);
        assert_eq!(HelpReader::at_section(doc, "PLANES AND").section, 1);
        assert_eq!(HelpReader::at_section(doc, "nowhere").section, 0);
        let real = HelpReader::at_section(crate::HELP, "inside the house");
        assert_eq!(real.sections[real.section].title, "Inside the house");
    }
}
