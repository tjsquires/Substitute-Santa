//! Placeholder sounds, made in code. A file with the same key in the
//! `sounds` folder replaces any of them: `sounds/sfx/bells.ogg` for
//! `sfx/bells`.

use hearken::synth::{wav_bytes, SAMPLE_RATE};
use hearken::MadeClips;

const SR: f32 = SAMPLE_RATE as f32;
use std::f32::consts::{PI, TAU};

/// Every sound key the game plays, so a test can check each is made.
#[cfg(test)]
pub(crate) const SOUNDS: &[&str] = &[
    "sfx/bells", "amb/wind", "sfx/chimney", "sfx/plane", "sfx/geese", "sfx/alt", "sfx/alt_good",
    "sfx/low", "sfx/gust", "sfx/hit", "sfx/bounce", "sfx/crash", "sfx/treetops", "sfx/trees", "sfx/land",
    "sfx/takeoff", "sfx/heart_lost", "sfx/heart_gain", "sfx/church", "sfx/whoosh", "sfx/text",
    "sfx/yard", "amb/room", "sfx/down", "sfx/up", "sfx/fire", "sfx/tree", "sfx/plate", "sfx/purr",
    "sfx/yowl", "sfx/growl", "sfx/bark", "sfx/treat", "sfx/stairs", "sfx/kid", "sfx/present",
    "sfx/munch", "sfx/step", "sfx/wall", "sfx/score", "sfx/wrap", "sfx/ahead", "sfx/mrrp",
    "sfx/star", "sfx/star_get", "sfx/star_appear", "sfx/hiss", "sfx/at_tree",
    "sfx/soft_land", "sfx/thud", "sfx/drone", "sfx/flash", "sfx/drone_down",
];

struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

fn len(seconds: f32) -> usize {
    (seconds * SR) as usize
}

/// Noise through a one-pole lowpass, shaped by `env(k)` over 0..1.
fn noise(seconds: f32, cutoff: f32, seed: u32, env: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut n = Noise(seed | 1);
    let a = (-TAU * cutoff / SR).exp();
    let mut y = 0.0;
    let total = len(seconds);
    (0..total)
        .map(|i| {
            y = a * y + (1.0 - a) * n.next();
            y * env(i as f32 / total as f32) * 2.5
        })
        .collect()
}

/// A sine sweep from `f0` to `f1` with a decay of `fall` (bigger is shorter).
fn tone_d(seconds: f32, f0: f32, f1: f32, amp: f32, fall: f32) -> Vec<f32> {
    let mut phase = 0.0f32;
    let n = len(seconds);
    (0..n)
        .map(|i| {
            let k = i as f32 / n as f32;
            phase += (f0 + (f1 - f0) * k) / SR;
            let attack = (i as f32 / (0.004 * SR)).min(1.0);
            (phase * TAU).sin() * amp * attack * (-fall * k).exp()
        })
        .collect()
}

fn tone(seconds: f32, f0: f32, f1: f32, amp: f32) -> Vec<f32> {
    tone_d(seconds, f0, f1, amp, 5.0)
}

/// A held tone with soft ends.
fn hum(seconds: f32, f: f32, amp: f32) -> Vec<f32> {
    let n = len(seconds);
    (0..n)
        .map(|i| {
            let k = i as f32 / n as f32;
            (i as f32 / SR * f * TAU).sin() * amp * (k * PI).sin()
        })
        .collect()
}

/// A bell: a few inharmonic partials ringing down.
fn bell(seconds: f32, f: f32, amp: f32) -> Vec<f32> {
    let mut out = tone_d(seconds, f, f, amp, 4.0);
    for (ratio, a) in [(2.0f32, 0.5f32), (2.76, 0.35), (5.4, 0.2), (8.9, 0.1)] {
        out = mix(out, tone_d(seconds, f * ratio, f * ratio, amp * a, 6.0 + ratio), 0.0);
    }
    out
}

/// One shake of sleigh bells: a handful of tiny bright jingles.
fn jingle(seed: u32, amp: f32) -> Vec<f32> {
    let mut n = Noise(seed | 1);
    let mut out = vec![0.0; len(0.25)];
    for i in 0..6 {
        let f = 3200.0 + (n.next() + 1.0) * 1400.0;
        let at = i as f32 * 0.025 + (n.next() + 1.0) * 0.01;
        out = mix(out, tone_d(0.18, f, f, amp, 14.0), at);
        out = mix(out, tone_d(0.12, f * 1.5, f * 1.5, amp * 0.4, 18.0), at);
    }
    out
}

fn mix(mut a: Vec<f32>, b: Vec<f32>, at: f32) -> Vec<f32> {
    let off = len(at);
    if a.len() < off + b.len() {
        a.resize(off + b.len(), 0.0);
    }
    for (i, s) in b.into_iter().enumerate() {
        a[off + i] += s;
    }
    a
}

/// Fits a loop to exactly `seconds`, wrapping any tail back to the start.
fn fit(mut a: Vec<f32>, seconds: f32) -> Vec<f32> {
    let n = len(seconds);
    if a.len() > n {
        let tail: Vec<f32> = a.split_off(n);
        for (i, s) in tail.into_iter().enumerate() {
            a[i % n] += s;
        }
    } else {
        a.resize(n, 0.0);
    }
    a
}

fn decay(k: f32) -> f32 {
    (1.0 - k).powi(3)
}

fn burst(k: f32) -> f32 {
    (k * 40.0).min(1.0) * (1.0 - k).powi(2)
}

fn swell(k: f32) -> f32 {
    (k * PI).sin()
}

/// Crackles from a fire: random little pops.
fn crackle(seconds: f32, seed: u32, rate: f32, amp: f32) -> Vec<f32> {
    let mut n = Noise(seed | 1);
    let mut out = noise(seconds, 500.0, seed + 1, |_| 0.12);
    let count = (seconds * rate) as usize;
    for i in 0..count {
        let at = (n.next() + 1.0) * 0.5 * (seconds - 0.05);
        out = mix(out, noise(0.03, 4000.0, seed + 10 + i as u32, decay), at);
    }
    out.into_iter().map(|s| s * amp).collect()
}

/// A honk: a buzzy falling tone.
fn honk(f: f32, amp: f32) -> Vec<f32> {
    let n = len(0.18);
    let mut phase = 0.0f32;
    (0..n)
        .map(|i| {
            let k = i as f32 / n as f32;
            phase += f * (1.0 - 0.15 * k) / SR;
            let saw = 2.0 * (phase - phase.floor()) - 1.0;
            saw * amp * (k * PI).sin()
        })
        .collect()
}

/// The loudest a sound may peak. Beds and loops sit under the effects.
fn ceiling(key: &str) -> f32 {
    match key {
        "amb/wind" | "amb/room" => 0.15,
        "sfx/bells" => 0.35,
        "sfx/fire" | "sfx/tree" | "sfx/purr" | "sfx/plate" | "sfx/star" => 0.45,
        _ => 0.9,
    }
}

fn make(key: &str) -> Option<Vec<f32>> {
    let mut samples = raw(key)?;
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let top = ceiling(key);
    if peak > 0.0 && (peak > top || key.starts_with("amb/")) {
        for s in &mut samples {
            *s *= top / peak;
        }
    }
    Some(samples)
}

fn raw(key: &str) -> Option<Vec<f32>> {
    Some(match key {
        // The sleigh: bells shaking in a trot.
        "sfx/bells" => {
            let mut out = vec![0.0; len(1.0)];
            for (i, at) in [0.0f32, 0.25, 0.5, 0.75].iter().enumerate() {
                out = mix(out, jingle(11 + i as u32, 0.3), *at);
            }
            fit(out, 1.0)
        }
        "amb/wind" => fit(noise(4.0, 700.0, 5, |k| 0.6 + 0.4 * (k * 2.0 * TAU).sin()), 4.0),
        // The house you're after: a crackling chimney and a soft chime.
        "sfx/chimney" => {
            let out = crackle(1.6, 21, 10.0, 0.8);
            let out = mix(out, bell(0.8, 1320.0, 0.25), 0.0);
            fit(out, 1.6)
        }
        "sfx/plane" => {
            let mut out = noise(2.0, 1800.0, 31, |_| 0.5);
            out = mix(out, hum(2.0, 140.0, 0.25), 0.0);
            out = mix(out, hum(2.0, 211.0, 0.12), 0.0);
            fit(out, 2.0)
        }
        "sfx/geese" => {
            let mut out = vec![0.0; len(1.2)];
            for (i, at) in [0.0f32, 0.22, 0.5, 0.65, 0.9].iter().enumerate() {
                out = mix(out, honk(380.0 + i as f32 * 37.0, 0.4), *at);
            }
            fit(out, 1.2)
        }
        "sfx/alt" => tone(0.07, 880.0, 880.0, 0.6),
        "sfx/alt_good" => mix(tone(0.12, 1320.0, 1320.0, 0.52), tone(0.12, 1760.0, 1760.0, 0.38), 0.06),
        "sfx/low" => mix(tone(0.08, 300.0, 300.0, 0.5), tone(0.08, 300.0, 300.0, 0.5), 0.12),
        "sfx/gust" => noise(1.4, 900.0, 41, swell),
        "sfx/hit" => mix(noise(0.6, 3000.0, 43, burst), tone(0.5, 200.0, 60.0, 0.7), 0.0),
        "sfx/bounce" => mix(tone(0.25, 180.0, 520.0, 0.6), noise(0.15, 2000.0, 47, burst), 0.0),
        "sfx/crash" => mix(noise(0.9, 1500.0, 53, decay), tone(0.6, 120.0, 40.0, 0.8), 0.0),
        "sfx/treetops" => {
            let mut out = noise(0.8, 5000.0, 59, swell);
            for i in 0..6 {
                out = mix(out, noise(0.04, 3000.0, 60 + i, decay), i as f32 * 0.11);
            }
            out
        }
        // Branch tips brushing the runners, with a twig snapping.
        "sfx/trees" => mix(noise(0.4, 7000.0, 157, swell), noise(0.04, 3500.0, 163, decay), 0.12),
        "sfx/land" => mix(noise(0.3, 900.0, 61, burst), jingle(63, 0.35), 0.05),
        "sfx/takeoff" => {
            let mut out = noise(1.0, 1200.0, 67, swell);
            for i in 0..4 {
                out = mix(out, jingle(70 + i, 0.3), i as f32 * 0.18);
            }
            out
        }
        "sfx/heart_lost" => mix(tone(0.25, 523.0, 523.0, 0.4), tone(0.4, 392.0, 380.0, 0.4), 0.18),
        "sfx/heart_gain" => mix(tone(0.2, 523.0, 523.0, 0.4), tone(0.35, 784.0, 784.0, 0.4), 0.12),
        "sfx/church" => bell(3.0, 196.0, 0.6),
        "sfx/whoosh" => noise(0.7, 2500.0, 71, |k| (k * PI).sin().powi(3)),
        // A phone buzzing in your pocket: Santa's texting.
        "sfx/text" => {
            let buzz = || noise(0.15, 180.0, 73, |_| 1.0);
            mix(mix(buzz(), buzz(), 0.22), tone(0.15, 1568.0, 1568.0, 0.2), 0.45)
        }
        "sfx/yard" => mix(bell(0.6, 1046.0, 0.3), bell(0.6, 1318.0, 0.3), 0.12),
        // A quiet house: a clock ticking.
        "amb/room" => {
            let mut out = noise(2.0, 300.0, 77, |_| 0.05);
            for i in 0..2 {
                out = mix(out, tone_d(0.03, 2200.0, 2200.0, 0.4, 20.0), i as f32);
            }
            fit(out, 2.0)
        }
        "sfx/down" => {
            let mut out = noise(1.2, 1500.0, 79, |k| 1.0 - k * 0.6);
            for i in 0..5 {
                out = mix(out, tone(0.05, 220.0 - i as f32 * 20.0, 150.0, 0.4), i as f32 * 0.22);
            }
            mix(out, noise(0.3, 600.0, 81, burst), 1.1)
        }
        "sfx/up" => {
            let mut out = noise(1.0, 1500.0, 83, swell);
            for i in 0..5 {
                out = mix(out, tone(0.05, 150.0 + i as f32 * 20.0, 220.0, 0.4), i as f32 * 0.18);
            }
            out
        }
        "sfx/fire" => fit(crackle(2.0, 85, 7.0, 0.6), 2.0),
        // Tree lights buzzing, an ornament tinkling now and then.
        "sfx/tree" => {
            let mut out = hum(2.0, 120.0, 0.05);
            out = mix(out, tone_d(0.4, 2637.0, 2637.0, 0.3, 8.0), 0.3);
            out = mix(out, tone_d(0.4, 3136.0, 3136.0, 0.2, 8.0), 1.2);
            fit(out, 2.0)
        }
        "sfx/plate" => fit(tone_d(0.2, 3400.0, 3400.0, 0.25, 12.0), 1.8),
        "sfx/purr" => {
            let n = len(1.5);
            let mut nz = Noise(87);
            fit(
                (0..n)
                    .map(|i| {
                        let t = i as f32 / SR;
                        nz.next() * (0.5 + 0.5 * (t * 25.0 * TAU).sin()) * 0.3 * (0.6 + 0.4 * (t / 1.5 * TAU).sin())
                    })
                    .collect(),
                1.5,
            )
        }
        "sfx/yowl" => tone_d(0.7, 700.0, 1300.0, 0.6, 1.5),
        // The cat gets up: a little rolled chirp going up.
        "sfx/mrrp" => {
            let n = len(0.35);
            let mut phase = 0.0f32;
            (0..n)
                .map(|i| {
                    let k = i as f32 / n as f32;
                    let t = i as f32 / SR;
                    phase += (500.0 + 350.0 * k) / SR;
                    let roll = 0.6 + 0.4 * (t * 30.0 * TAU).sin();
                    (phase * TAU).sin() * 0.45 * roll * swell(k)
                })
                .collect()
        }
        "sfx/growl" => {
            let n = len(1.2);
            let mut nz = Noise(89);
            let base = (0..n)
                .map(|i| {
                    let t = i as f32 / SR;
                    nz.next() * (0.5 + 0.5 * (t * 32.0 * TAU).sin()) * swell(t / 1.2)
                })
                .collect::<Vec<f32>>();
            mix(base, hum(1.2, 90.0, 0.4), 0.0)
        }
        "sfx/bark" => {
            let woof = |s| mix(tone_d(0.15, 520.0, 300.0, 0.7, 4.0), noise(0.12, 2000.0, s, burst), 0.0);
            mix(woof(91), woof(93), 0.25)
        }
        "sfx/treat" => {
            let mut out = noise(0.25, 3000.0, 95, swell);
            for i in 0..4 {
                out = mix(out, noise(0.05, 2500.0, 96 + i, decay), 0.5 + i as f32 * 0.12);
            }
            out
        }
        // Someone on the stairs: creaks and slow steps.
        "sfx/stairs" => {
            let mut out = vec![0.0; len(1.4)];
            out = mix(out, tone_d(0.35, 260.0, 300.0, 0.3, 3.0), 0.05);
            out = mix(out, noise(0.12, 400.0, 101, decay), 0.4);
            out = mix(out, noise(0.12, 400.0, 103, decay), 1.1);
            fit(out, 1.4)
        }
        "sfx/kid" => mix(tone_d(0.25, 520.0, 560.0, 0.4, 1.0), tone_d(0.35, 600.0, 760.0, 0.4, 1.0), 0.28),
        "sfx/present" => {
            let out = noise(0.4, 4000.0, 105, swell);
            mix(mix(out, bell(0.8, 1568.0, 0.3), 0.3), bell(0.8, 2093.0, 0.25), 0.45)
        }
        "sfx/munch" => {
            let mut out = vec![0.0; len(0.9)];
            for i in 0..5 {
                out = mix(out, noise(0.08, 2200.0, 107 + i, decay), i as f32 * 0.16);
            }
            out
        }
        "sfx/step" => noise(0.08, 700.0, 113, decay),
        // A soft wooden tick: the chimney's dead ahead.
        "sfx/ahead" => tone_d(0.06, 1500.0, 1300.0, 0.35, 60.0),
        // A cat hiss: breathy noise that swells and cuts off.
        "sfx/hiss" => noise(0.45, 7000.0, 131, swell),
        // Arrivals in the house. Tree: two little jingle bells, up.
        "sfx/at_tree" => mix(bell(0.5, 2349.0, 0.3), bell(0.6, 3136.0, 0.25), 0.08),
        // Landings: a sparkle of bells for soft, a dull clunk for a thud.
        "sfx/soft_land" => mix(mix(bell(0.5, 2093.0, 0.2), bell(0.5, 2637.0, 0.2), 0.07), bell(0.6, 3136.0, 0.2), 0.14),
        // A delivery drone: four buzzing rotors, a little out of tune.
        "sfx/drone" => {
            let mut out = noise(1.0, 3000.0, 151, |_| 0.12);
            for f in [410.0f32, 437.0, 466.0, 492.0] {
                out = mix(out, tone_d(1.0, f, f, 0.12, 0.0), 0.0);
                out = mix(out, tone_d(1.0, f * 2.0, f * 2.0, 0.05, 0.0), 0.0);
            }
            fit(out, 1.0)
        }
        // Rudolph's nose: a bright rising zap.
        "sfx/flash" => mix(tone_d(0.25, 900.0, 3800.0, 0.3, 6.0), noise(0.2, 6000.0, 153, decay), 0.0),
        // A drone going down: rotors winding down, then a crunch.
        "sfx/drone_down" => mix(tone_d(0.9, 900.0, 180.0, 0.3, 2.0), noise(0.3, 2500.0, 157, decay), 0.85),
        "sfx/thud" => mix(tone_d(0.25, 90.0, 50.0, 0.8, 9.0), noise(0.15, 400.0, 137, decay), 0.0),
        // Rustling wrapping paper while you set presents out.
        "sfx/wrap" => fit(noise(1.0, 5000.0, 119, |k| 0.5 + 0.5 * (k * 6.0 * TAU).sin().abs()), 1.0),
        "sfx/wall" => mix(tone(0.12, 110.0, 80.0, 0.6), noise(0.08, 800.0, 117, decay), 0.0),
        "sfx/score" => {
            let mut out = vec![0.0; len(0.8)];
            for (i, f) in [784.0f32, 988.0, 1175.0, 1568.0].iter().enumerate() {
                out = mix(out, tone(0.25, *f, *f, 0.3), i as f32 * 0.09);
            }
            out
        }
        // The Christmas Eve star: little high chimes twinkling, tails wrapped
        // back to the start so it loops cleanly.
        "sfx/star" => {
            let mut out = vec![0.0; len(2.0)];
            let notes = [2637.0f32, 3136.0, 3520.0, 3951.0, 4699.0, 5274.0];
            let mut n = Noise(127);
            for i in 0..12 {
                let f = notes[((n.next() + 1.0) * 0.5 * 5.99) as usize];
                let at = i as f32 * (2.0 / 12.0) + (n.next() + 1.0) * 0.05;
                out = mix(out, tone_d(0.6, f, f, 0.15, 7.0), at);
            }
            fit(out, 2.0)
        }
        // A star's out: blink blink, two quick high bells.
        "sfx/star_appear" => {
            let mut out = vec![0.0; len(0.7)];
            out = mix(out, bell(0.35, 2637.0, 0.22), 0.0);
            out = mix(out, bell(0.35, 3136.0, 0.22), 0.16);
            out
        }
        // Caught the star: a quick run of chimes going up.
        "sfx/star_get" => {
            let mut out = vec![0.0; len(1.0)];
            for (i, f) in [1568.0f32, 1976.0, 2349.0, 2637.0, 3136.0, 3951.0].iter().enumerate() {
                out = mix(out, bell(0.5, *f, 0.18), i as f32 * 0.06);
            }
            out
        }
        _ => return None,
    })
}

/// The built-in sounds, made the first time each is asked for.
pub fn clips() -> MadeClips {
    MadeClips::new(|key| make(key).map(|s| wav_bytes(&s, SAMPLE_RATE)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_the_game_plays_is_made_and_none_clip() {
        for key in SOUNDS {
            let s = make(key).unwrap_or_else(|| panic!("{key} isn't made"));
            assert!(!s.is_empty(), "{key}");
            let peak = s.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak <= ceiling(key) + 1e-6, "{key} peaks at {peak}");
        }
    }
}
