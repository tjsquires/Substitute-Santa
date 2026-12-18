//! One night's run: hearts, score, the clock and how hard it's getting.

use crate::words;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A five-minute night, 9 PM to sunrise.
    Eve,
    /// Until the hearts run out.
    Endless,
    /// No clock, no score, nothing to lose: the reindeer teach you.
    Practice,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Eve => "Timed mode",
            Mode::Endless => "Endless Mode",
            Mode::Practice => "Practice Mode",
        }
    }
}

pub const MAX_HEARTS: u32 = 3;
/// The Christmas Eve night, in real seconds.
pub const NIGHT_SECONDS: f64 = 300.0;
/// The night runs from 9 PM to 6 AM.
pub const NIGHT_HOURS: f64 = 9.0;
pub const START_HOUR: f64 = 21.0;

pub const DELIVERY_POINTS: u32 = 100;
pub const SOFT_LANDING_POINTS: u32 = 25;
pub const CLEAN_HOUSE_POINTS: u32 = 50;
pub const COOKIE_POINTS: u32 = 25;
/// Seconds of flying a delivery can take and still earn a speed bonus.
pub const QUICK_SECONDS: f64 = 40.0;

/// What a finished delivery earned, for the line spoken on takeoff.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Delivery {
    pub presents: u32,
    pub soft_landing: bool,
    pub clean_house: bool,
    pub flight_seconds: f64,
}

impl Delivery {
    pub fn quick_bonus(&self) -> u32 {
        ((QUICK_SECONDS - self.flight_seconds).max(0.0) * 2.0).round() as u32
    }

    pub fn points(&self) -> u32 {
        DELIVERY_POINTS * self.presents.max(1)
            + if self.soft_landing { SOFT_LANDING_POINTS } else { 0 }
            + if self.clean_house { CLEAN_HOUSE_POINTS } else { 0 }
            + self.quick_bonus()
    }
}

pub struct Run {
    pub mode: Mode,
    pub hearts: u32,
    pub score: u32,
    pub delivered: u32,
    /// Real seconds since the night began.
    pub elapsed: f64,
    /// Which Santa texts have been sent.
    pub texts_sent: usize,
    /// The night's last hour that has been rung.
    pub hours_rung: u32,
    /// Seconds the clock stays stopped, from a star.
    pub hold: f64,
    /// Houses in a row without losing a heart.
    pub streak: u32,
    pub best_streak: u32,
}

/// Each house in a streak adds this much to the multiplier...
pub const STREAK_STEP: f64 = 0.25;
/// ...up to this.
pub const STREAK_MAX: f64 = 3.0;

impl Run {
    pub fn new(mode: Mode) -> Run {
        Run {
            mode,
            hearts: MAX_HEARTS,
            score: 0,
            delivered: 0,
            elapsed: 0.0,
            texts_sent: 0,
            hours_rung: 0,
            hold: 0.0,
            streak: 0,
            best_streak: 0,
        }
    }

    /// What this house's points get multiplied by: one, plus a quarter
    /// for every house before it in the streak, up to three.
    pub fn multiplier(&self) -> f64 {
        (1.0 + self.streak as f64 * STREAK_STEP).min(STREAK_MAX)
    }

    /// How hard the night is: 0 at the start, about 1 a house.
    pub fn difficulty(&self) -> f64 {
        match self.mode {
            Mode::Endless => self.delivered as f64,
            Mode::Practice => 0.0,
            // The night gets busier as it goes, as well as house by house.
            // A short night, so it climbs fast: about 17 by sunrise for a
            // good run, same as Endless around house 17.
            Mode::Eve => self.delivered as f64 * 0.7 + self.elapsed / NIGHT_SECONDS * 13.5,
        }
    }

    /// Takes a heart; true when that was the last one.
    pub fn lose_heart(&mut self) -> bool {
        if self.mode == Mode::Practice {
            return false;
        }
        self.hearts = self.hearts.saturating_sub(1);
        self.streak = 0;
        self.hearts == 0
    }

    /// Milk and cookies: a heart back, or points when you're full.
    /// True when it was a heart.
    pub fn cookies(&mut self) -> bool {
        if self.hearts < MAX_HEARTS {
            self.hearts += 1;
            true
        } else {
            self.score += COOKIE_POINTS;
            false
        }
    }

    pub fn deliver(&mut self, d: &Delivery) -> u32 {
        let p = (d.points() as f64 * self.multiplier()).round() as u32;
        self.score += p;
        self.delivered += 1;
        if self.mode != Mode::Practice {
            self.streak += 1;
            self.best_streak = self.best_streak.max(self.streak);
        }
        p
    }

    /// Advances the clock; returns an hour to ring when one has struck.
    pub fn tick(&mut self, dt: f64) -> Option<u32> {
        if self.hold > 0.0 {
            // A star stopped the clock.
            self.hold = (self.hold - dt).max(0.0);
            return None;
        }
        self.elapsed += dt;
        if self.mode != Mode::Eve {
            return None;
        }
        let hours = (self.elapsed / NIGHT_SECONDS * NIGHT_HOURS).floor() as u32;
        if hours > self.hours_rung && hours < NIGHT_HOURS as u32 {
            self.hours_rung = hours;
            return Some(((START_HOUR as u32) + hours) % 24);
        }
        None
    }

    pub fn sunrise(&self) -> bool {
        self.mode == Mode::Eve && self.elapsed >= NIGHT_SECONDS
    }

    /// The time on the night's clock, as a 24-hour fraction.
    pub fn hour(&self) -> f64 {
        (START_HOUR + self.elapsed.min(NIGHT_SECONDS) / NIGHT_SECONDS * NIGHT_HOURS) % 24.0
    }

    pub fn status(&self) -> String {
        if self.mode == Mode::Practice {
            return format!("Practice Mode. {} delivered.", self.delivered);
        }
        let hearts = words::hearts(self.hearts);
        let mut s = format!(
            "{hearts}. {} delivered, {} points.",
            self.delivered, self.score
        );
        if self.mode == Mode::Eve {
            s.push_str(&format!(
                " {}. About {} till sunrise.",
                words::clock(self.hour()),
                words::minutes_left(NIGHT_SECONDS - self.elapsed)
            ));
            if self.hold > 0.0 {
                s.push_str(&format!(" Your star's holding the clock for {} more.", words::minutes_left(self.hold)));
            }
        }
        s
    }

    /// A Santa text due after this delivery, if one is.
    pub fn text_due(&mut self) -> Option<&'static str> {
        // Said on the way into a house. Timed mode gets three: after the
        // first house, halfway, and near sunrise. Endless, every fourth.
        let texts = words::SANTA_TEXTS;
        let last = texts.len() - 1;
        let n = self.texts_sent;
        let t = match self.mode {
            Mode::Practice => return None,
            Mode::Eve => {
                let part = self.elapsed / NIGHT_SECONDS;
                match n {
                    0 if self.delivered >= 1 => texts[0],
                    1 if part >= 0.5 => texts[1 + (self.score as usize / 7) % (last - 1)],
                    2 if part >= 0.8 => texts[last],
                    _ => return None,
                }
            }
            Mode::Endless => {
                if self.delivered < 1 + 4 * n as u32 {
                    return None;
                }
                // The near-sunrise one doesn't fit a night with no sunrise.
                texts[n % last]
            }
        };
        self.texts_sent += 1;
        Some(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_streak_multiplies_points_and_a_lost_heart_ends_it() {
        let mut r = Run::new(Mode::Endless);
        let d = Delivery { presents: 1, ..Delivery::default() };
        let base = d.points();
        assert_eq!(r.deliver(&d), base);
        assert_eq!(r.deliver(&d), (base as f64 * 1.25).round() as u32);
        for _ in 0..10 {
            r.deliver(&d);
        }
        assert_eq!(r.deliver(&d), base * 3);
        r.lose_heart();
        assert_eq!(r.deliver(&d), base);
        assert_eq!(r.best_streak, 13);
    }

    #[test]
    fn hearts_stop_at_zero_and_cookies_cap_them() {
        let mut r = Run::new(Mode::Endless);
        assert!(r.cookies() == false && r.hearts == MAX_HEARTS && r.score == COOKIE_POINTS);
        assert!(!r.lose_heart());
        assert!(r.cookies());
        assert_eq!(r.hearts, MAX_HEARTS);
        r.lose_heart();
        r.lose_heart();
        assert!(r.lose_heart());
        assert!(r.lose_heart());
        assert_eq!(r.hearts, 0);
    }

    #[test]
    fn a_clean_quick_soft_delivery_earns_every_bonus() {
        let d = Delivery {
            presents: 1,
            soft_landing: true,
            clean_house: true,
            flight_seconds: 20.0,
        };
        assert_eq!(d.points(), 100 + 25 + 50 + 40);
        let slow = Delivery {
            flight_seconds: 90.0,
            ..Default::default()
        };
        assert_eq!(slow.points(), 100);
        let three = Delivery { presents: 3, flight_seconds: 90.0, ..Default::default() };
        assert_eq!(three.points(), 300);
    }

    #[test]
    fn the_night_rings_eight_hours_and_ends_at_sunrise() {
        let mut r = Run::new(Mode::Eve);
        let mut rung = Vec::new();
        while !r.sunrise() {
            if let Some(h) = r.tick(0.5) {
                rung.push(h);
            }
        }
        assert_eq!(rung, [22, 23, 0, 1, 2, 3, 4, 5]);
        assert!(Run::new(Mode::Endless).tick(1000.0).is_none());
    }
}
