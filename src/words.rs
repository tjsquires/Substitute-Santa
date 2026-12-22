//! Everything the game says that isn't a menu: Santa's texts, the
//! families, and how numbers are read out.

pub const INTRO: &[&str] = &[
    "New text from Santa. Ho ho ho! So, big news. Mrs. Claus and I are taking Christmas off. We're going to the Bahamas. She booked it back in July. She put on that one outfit, sang \"Santa Baby\" to me, and, well, anyway. Suffice it to say, I'm busy this year.",
    "The elves say you're the best sleigh driver who answered the ad. You were also the only one who answered the ad. Just remember, if Christmas gets ruined, that's squarely on your shoulders. Ho ho hooo!",
    "Before I fly out, I'll take you through a practice run in my fancy new sleigh simulator. I vibe coded it! Just pick Practice Mode on the menu, and we'll get started. Ho ho hooooo!",
    "Or don't, and rely on the manual. Whatever flies your sleigh.",
];

pub const SANTA_TEXTS: &[&str] = &[
    "Text from Santa. Landed safe! There are no chimneys on the beach. I keep looking up anyway.",
    "Text from Santa. Mrs. Claus says I'm not allowed to check on you every five minutes. It's been four.",
    "Text from Santa. Pro tip. The Hendersons' dog is all bark. Every other dog is all bite. Bring treats.",
    "Text from Santa. I got a sunburn in the shape of a beard. Mrs. Claus took pictures. A lot of pictures.",
    "Text from Santa. Rudolph sent me a picture of you. Nice hat.",
    "Text from Santa. Some guy asked if I was Santa. I told him I'm his cousin, Randy. Randy's having a great time.",
    "Text from Santa. The elves want to know if you're eating the cookies. Don't answer that. I already know.",
    "Text from Santa. A pina colada is just eggnog on vacation. I've had four. For research.",
    "Text from Santa. Mrs. Claus built the workshop out of sand. It's nicer than the real one.",
    "Text from Santa. You're a natural.",
    "Text from Santa. Tried snorkeling. Got my beard stuck in the snorkel. Mrs. Claus took more pictures.",
    "Text from Santa. Hey, just ignore that last picture I sent you. I meant to send it to Mrs. Claus for next Christmas when I'm away.",
];

pub const FAMILIES: &[&str] = &[
    "Hendersons", "Garcias", "Nguyens", "Kowalskis", "Patels", "Johanssons", "Murphys",
    "Rosses", "Kims", "Abernathys", "Delgados", "Fitzgeralds", "Lindqvists",
    "O'Briens", "Petrovs", "Silvas", "Tanakas", "Van Dykes", "Weinbergs", "Yamamotos", "Zielinskis",
    "Baptistes", "Coopers", "Dubois", "Eriksens", "Gallaghers", "Ibrahims", "Grovers", "Irvins",
    "Squires",
];

pub const PRESENTS: &[&str] = &[
    "a train set", "a sweater with a moose on it", "a drum kit", "a telescope",
    "a puzzle with one piece missing", "a puppy-shaped pillow", "a chemistry set", "fuzzy socks",
    "a skateboard", "a box of crayons", "a remote control helicopter", "a karaoke machine",
    "a book about dragons", "a rubber chicken", "a hockey stick", "a snow globe",
    "a Lego set", "a new phone", "handcuffs", "Rock 'Em Sock 'Em Robots", "a Bop It", "a drone",
    "a subscription to BetterHelp", "a Barbie", "a set of pots and pans", "a board game",
    "a whoopee cushion", "a lump of coal", "the newest vibe coded audio game", "a TV",
    "a back massager", "two pounds of beef jerky",
];

/// What gets said after "You leave ...", for the presents that need a
/// comment. A house gets at most one of these.
pub const PRESENT_ASIDES: &[(&str, &str)] = &[
    ("a drum kit", "Sorry, neighbors."),
    ("a box of crayons", "The big one, with the sharpener in the back."),
    ("handcuffs", "Fuzzy ones. Oh. Ohhhh! Gross!"),
    ("a subscription to BetterHelp", "Uh huh. Better not ask."),
    ("a lump of coal", "Naughty, naughty."),
    ("the newest vibe coded audio game", "Awesome!"),
    ("a back massager", "Waterproof, ten speeds, whisper quiet. That's a lot of features for a back massager."),
    ("two pounds of beef jerky", "Yummy."),
];

pub fn present_aside(present: &str) -> Option<&'static str> {
    PRESENT_ASIDES.iter().find(|(p, _)| *p == present).map(|(_, a)| *a)
}

/// `{family}` becomes "the Hendersons" when it's said.
pub const COOKIE_LINES: &[&str] = &[
    "Chocolate chip. Somebody waited up for Santa, didn't they?",
    "Gingerbread men. You bite the legs off first so they can't run. Everybody does that, right?",
    "Sugar cookies with way too many sprinkles. There are sprinkles in the sleigh now. There will always be sprinkles in the sleigh.",
    "Oatmeal raisin. You thought it was chocolate chip. Everybody always thinks it's chocolate chip.",
    "Snickerdoodles, and a carrot for the reindeer. You eat the carrot too. Don't tell Comet.",
    "Shortbread, and a note that says please don't eat all of them. Whoops.",
    "A protein cookie? What the hell is this garbage? Ugh.",
    "A brookie? Mmmm. Nice surprise.",
    "Goat milk? Are they trying to kill you? Bottoms up.",
    "And this is what {family} do with expired milk. Disgusting.",
    "Oh, chocolate milk and a chocolate cookie? Bless this family.",
    "Almond milk? Why do they call it milk? We all know it's really just nut juice.",
    "Can't beat a good Oreo. Mmmmmm.",
    "Crumbl cookies? Heck yeah.",
    "Oatmeal chocolate chip raisin? Grandma made these, for sure.",
    "Brown butter chocolate toffee cookies? Ahh, if only you had the recipe.",
];

/// What Santa texts when the night is over, by how it went.
pub fn santa_reaction(delivered: u32, out_of_hearts: bool) -> &'static str {
    match (delivered, out_of_hearts) {
        (0, _) => "Text from Santa. So, zero. Zero presents. After the confidence I had in you? Such a letdown.",
        (1..=3, true) => "Text from Santa. Rough night? Happens to the best of us. Ask me about 1987 sometime. Actually, don't.",
        (1..=5, _) => "Text from Santa. Not bad for your first night! Not me, but I'm the best!",
        (6..=11, _) => "Text from Santa. Look at you! The elves are making you a little name tag. They spelled it wrong, but it's the thought that counts.",
        (12..=19, _) => "Text from Santa. Wow. Okay. I might stay down here another week.",
        _ => "Text from Santa. Okay, you're hired. Like, permanently. I'm buying a boat.",
    }
}

/// Small numbers as words, for lines that read better that way.
pub fn number_word(n: u32) -> String {
    const W: [&str; 21] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen",
        "nineteen", "twenty",
    ];
    W.get(n as usize).map(|w| w.to_string()).unwrap_or_else(|| n.to_string())
}

pub fn hearts(n: u32) -> String {
    match n {
        1 => "1 heart".into(),
        n => format!("{n} hearts"),
    }
}

pub fn meters(m: f64) -> String {
    let m = m.round() as i64;
    if m == 1 {
        "1 meter".into()
    } else {
        format!("{m} meters")
    }
}

/// A 24-hour fraction as a clock: "11:40 PM".
pub fn clock(hour: f64) -> String {
    let total = (hour * 60.0).floor() as i64;
    let h24 = (total / 60).rem_euclid(24);
    let m = total.rem_euclid(60);
    let (h, ampm) = match h24 {
        0 => (12, "AM"),
        1..=11 => (h24, "AM"),
        12 => (12, "PM"),
        _ => (h24 - 12, "PM"),
    };
    format!("{h}:{m:02} {ampm}")
}

/// The church bell's hour: "Midnight", "1 AM".
pub fn hour_name(h: u32) -> String {
    match h {
        0 => "Midnight".into(),
        12 => "Noon".into(),
        1..=11 => format!("{h} AM"),
        _ => format!("{} PM", h - 12),
    }
}

/// "a, b and c".
pub fn and_list(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// A line with its first letter capitalized: control names start "the ...".
pub fn cap(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

pub fn minutes_left(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as i64;
    match (s / 60, s % 60) {
        (0, 1) => "1 second".into(),
        (0, s) => format!("{s} seconds"),
        (1, _) => "1 minute".into(),
        (m, _) => format!("{m} minutes"),
    }
}

/// A direction relative to where you face, in degrees clockwise: "2 o'clock".
pub fn oclock(rel: f64) -> String {
    let r = rel.rem_euclid(360.0);
    let mut h = ((r / 30.0).round() as i64) % 12;
    if h == 0 {
        h = 12;
    }
    if h == 12 {
        "straight ahead".into()
    } else if h == 6 {
        "behind you".into()
    } else {
        format!("at {h} o'clock")
    }
}

/// Left or right of you, for warnings: "from the left".
pub fn side(rel: f64) -> &'static str {
    let r = rel.rem_euclid(360.0);
    if !(20.0..=340.0).contains(&r) {
        "ahead"
    } else if r < 160.0 {
        "from the right"
    } else if r <= 200.0 {
        "from behind"
    } else {
        "from the left"
    }
}

/// On the title after the game turned 3D sound off, because the last start
/// crashed while OpenAL was getting going (src/hrtf.rs).
pub const THREE_D_OFF_AFTER_CRASH: &str = "Heads up! Last time you played, the game crashed while it was getting the 3D sound going. \
Sorry about that. So I've switched 3D sound off for now. You'll still hear everything, it's just plain left and right instead. \
Feeling brave? You can turn it back on in Settings.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks_and_directions_read_right() {
        assert_eq!(clock(23.5), "11:30 PM");
        assert_eq!(clock(0.25), "12:15 AM");
        assert_eq!(clock(5.99), "5:59 AM");
        assert_eq!(oclock(0.0), "straight ahead");
        assert_eq!(oclock(-60.0), "at 10 o'clock");
        assert_eq!(oclock(185.0), "behind you");
        assert_eq!(side(270.0), "from the left");
        assert_eq!(minutes_left(125.0), "2 minutes");
        assert_eq!(hour_name(0), "Midnight");
    }
}
