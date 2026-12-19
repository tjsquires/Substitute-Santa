use substitute_santa::play::{Play, Probe, Stage};
use substitute_santa::{ChristmasGame, Mode, Title};
use hearken::{Call, Headless, InputEvent, Key};

/// The title, past Santa's first-launch text.
fn start() -> Headless<ChristmasGame> {
    let mut h = Headless::new((), Title::new());
    assert_eq!(h.app.top_name(), "intro");
    h.clear();
    h.press(Key::Escape);
    h
}

fn said(h: &Headless<ChristmasGame>) -> String {
    h.spoken().join(" | ")
}

#[test]
fn a_new_player_starts_on_practice_flight() {
    let h = start();
    assert!(h.spoken()[1].starts_with("Practice Mode."), "{}", said(&h));
}

#[test]
fn the_title_lists_both_nights() {
    let mut h = start();
    assert_eq!(h.spoken()[0], "Substitute Santa.");
    h.press(Key::Home);
    h.clear();
    h.press(Key::Down);
    assert!(said(&h).starts_with("Endless Mode."), "{}", said(&h));
}

#[test]
fn the_first_launch_starts_with_santas_text_and_escape_skips_it() {
    let mut h = Headless::new((), Title::new());
    assert_eq!(h.app.top_name(), "intro");
    assert!(said(&h).contains("Bahamas"), "{}", said(&h));
    h.press(Key::Escape);
    assert_eq!(h.app.top_name(), "title");
    assert!(h.app.ctx.settings.game.heard_intro);
    h.press(Key::Home);
    h.clear();
    h.press(Key::Return);
    assert_eq!(h.app.top_name(), "play");
    assert!(said(&h).contains("First stop: the"), "{}", said(&h));
}

/// Flies a whole delivery by the numbers: steer at the chimney, drop to
/// the roof, brake in, then walk to the tree and back.
#[test]
fn a_whole_delivery_by_ear() {
    let probe = Probe::default();
    let mut h = Headless::new((), Play::with_seed(Mode::Endless, Some(42)).with_probe(probe.clone()));
    let dt = 1.0 / 30.0;
    let mut held: Vec<Key> = Vec::new();
    let set = |h: &mut Headless<ChristmasGame>, held: &mut Vec<Key>, want: &[Key]| {
        for k in held.clone() {
            if !want.contains(&k) {
                h.send(InputEvent::key_up(k));
            }
        }
        for k in want {
            if !held.contains(k) {
                h.send(InputEvent::key(*k));
            }
        }
        *held = want.to_vec();
    };
    let play = |_h: &Headless<ChristmasGame>| -> (Stage, f64, f64, f64) {
        let p = probe.borrow();
        (p.stage.unwrap(), p.bearing, p.distance, p.above_roof)
    };
    let mut landed = false;
    for _ in 0..(30 * 120) {
        let (stage, bearing, d, above) = play(&h);
        if stage != Stage::Flying {
            landed = true;
            break;
        }
        let mut want = Vec::new();
        if bearing > 4.0 {
            want.push(Key::Right);
        } else if bearing < -4.0 {
            want.push(Key::Left);
        }
        // Keep clear of hazards' height band by holding altitude until
        // close, then come down to just above the roof.
        if d < 70.0 && above > 2.5 {
            want.push(Key::Down);
        } else if above < 1.0 {
            want.push(Key::Up);
        }
        if d < 70.0 {
            want.push(Key::Z);
        }
        set(&mut h, &mut held, &want);
        h.frame(dt);
    }
    assert!(landed, "never landed: {}", said(&h));
    set(&mut h, &mut held, &[]);
    for _ in 0..60 {
        h.frame(dt);
    }
    assert_eq!(play(&h).0, Stage::Inside, "{}", said(&h));
    assert!(said(&h).contains("living room"));

    // Walk to the tree, leave the present, walk back, climb out.
    let walk_to = |h: &mut Headless<ChristmasGame>, held: &mut Vec<Key>, target: Option<(f64, f64)>| {
        for _ in 0..(30 * 20) {
            let room = probe.borrow().clone();
            let t = target.unwrap_or(room.tree);
            let (dx, dy) = (t.0 - room.me.0, t.1 - room.me.1);
            if dx.hypot(dy) < 0.4 {
                break;
            }
            let mut want = Vec::new();
            if dx > 0.2 {
                want.push(Key::Right);
            } else if dx < -0.2 {
                want.push(Key::Left);
            }
            if dy > 0.2 {
                want.push(Key::Up);
            } else if dy < -0.2 {
                want.push(Key::Down);
            }
            // Stand still while someone's on the stairs.
            if room.footsteps {
                want.clear();
            }
            set(h, held, &want);
            h.frame(dt);
            if room.growling {
                h.press(Key::Space);
            }
        }
        set(h, held, &[]);
    };
    walk_to(&mut h, &mut held, None);
    // Hold the action button till every present is down.
    h.send(InputEvent::key(Key::Space));
    for _ in 0..(30 * 5) {
        h.frame(dt);
        if said(&h).contains("You leave") {
            break;
        }
    }
    h.send(InputEvent::key_up(Key::Space));
    assert!(said(&h).contains("You leave"), "{}", said(&h));
    walk_to(&mut h, &mut held, Some((0.0, 0.3)));
    h.press(Key::Space);
    for _ in 0..60 {
        h.frame(dt);
    }
    let p = probe.borrow().clone();
    assert_eq!(p.stage, Some(Stage::Flying), "{}", said(&h));
    assert_eq!(p.delivered, 1);
    assert!(said(&h).contains("Delivered!"), "{}", said(&h));
}

#[test]
fn losing_the_last_heart_ends_the_night() {
    let mut h = Headless::new((), Play::with_seed(Mode::Endless, Some(1)));
    // Dive into the treetops three times.
    h.send(InputEvent::key(Key::Down));
    for _ in 0..(30 * 30) {
        h.frame(1.0 / 30.0);
        if h.app.top_name() == "results" {
            break;
        }
    }
    assert_eq!(h.app.top_name(), "results", "{}", said(&h));
    assert!(said(&h).contains("Out of hearts"), "{}", said(&h));
    // The branches whip by before the treetops get you.
    let played: Vec<String> = h
        .sounds
        .calls()
        .into_iter()
        .filter_map(|c| match c {
            Call::Play { key, .. } => Some(key.to_string()),
            _ => None,
        })
        .collect();
    let crash = played.iter().position(|k| k == "sfx/treetops").expect("never hit the trees");
    assert!(played[..crash].iter().any(|k| k == "sfx/trees"), "no warning before the treetops");
}

#[test]
fn christmas_eve_ends_at_sunrise() {
    let mut h = Headless::new((), Play::with_seed(Mode::Eve, Some(5)).starting_at(299.0));
    for _ in 0..60 {
        h.frame(1.0 / 30.0);
    }
    assert_eq!(h.app.top_name(), "results");
    assert!(said(&h).contains("Sunrise"), "{}", said(&h));
}

#[test]
fn the_help_reads_a_line_at_a_time_and_jumps_sections() {
    let mut h = start();
    h.press(Key::Home);
    for _ in 0..7 {
        h.press(Key::Down);
    }
    h.clear();
    h.press(Key::Return); // Help
    assert_eq!(h.app.top_name(), "help");
    let first = said(&h);
    assert!(first.contains("Down arrow reads the next line"), "{first}");
    h.clear();
    h.press(Key::Down);
    let second = said(&h);
    assert!(!second.is_empty() && second != first);
    h.clear();
    h.press(Key::Right);
    assert!(!said(&h).is_empty());
    h.press(Key::Escape);
    assert_eq!(h.app.top_name(), "title");
}

#[test]
fn down_rolls_through_the_help_into_the_next_section() {
    let mut h = start();
    h.press(Key::End);
    h.press(Key::Up); // Help, just above Quit
    h.press(Key::Return);
    assert_eq!(h.app.top_name(), "help");
    // The first section is three lines; the opening read the first.
    h.press(Key::Down);
    h.press(Key::Down);
    h.clear();
    h.press(Key::Down);
    assert!(said(&h).starts_with("Getting around these menus."), "{}", said(&h));
    h.clear();
    h.press(Key::Up);
    assert!(said(&h).starts_with("The job."), "{}", said(&h));
    h.clear();
    h.press(Key::Up);
    h.press(Key::Up);
    h.clear();
    h.press(Key::Up);
    assert!(said(&h).contains("top of the help"), "{}", said(&h));
    // Right to the last section, then Down off its end.
    for _ in 0..30 {
        h.press(Key::Right);
    }
    for _ in 0..10 {
        h.press(Key::Down);
    }
    assert!(said(&h).contains("end of the help"), "{}", said(&h));
}

#[test]
fn santas_text_moves_with_the_arrows() {
    let mut h = start();
    // Santa's message, on the title menu.
    h.press(Key::Home);
    for _ in 0..5 {
        h.press(Key::Down);
    }
    h.clear();
    h.press(Key::Return);
    assert_eq!(h.app.top_name(), "intro");
    let first = said(&h);
    h.clear();
    h.press(Key::Down);
    let second = said(&h);
    assert!(!second.is_empty() && !first.contains(&second), "{second}");
    h.clear();
    h.press(Key::Up);
    assert!(said(&h).contains("Bahamas"), "{}", said(&h));
    assert_eq!(h.app.top_name(), "intro");
}

#[test]
fn leaving_from_the_pause_menu_asks_first() {
    let mut h = Headless::new((), Play::with_seed(Mode::Endless, Some(3)));
    h.app.ctx.settings.game.heard_intro = true;
    h.press(Key::Escape);
    assert_eq!(h.app.top_name(), "pause");
    for _ in 0..3 {
        h.press(Key::Down);
    }
    h.clear();
    h.press(Key::Return);
    assert!(said(&h).contains("Leave this night?"), "{}", said(&h));
    assert_eq!(h.app.top_name(), "pause");
    // Moving off calls it off.
    h.press(Key::Up);
    h.press(Key::Down);
    h.clear();
    h.press(Key::Return);
    assert!(said(&h).contains("Leave this night?"), "{}", said(&h));
    // Waiting too long calls it off too.
    for _ in 0..(30 * 5) {
        h.frame(1.0 / 30.0);
    }
    h.clear();
    h.press(Key::Return);
    assert_eq!(h.app.top_name(), "pause");
    h.press(Key::Return);
    assert_eq!(h.app.top_name(), "title");
}

#[test]
fn the_score_holds_still_for_a_moment() {
    let mut h = Headless::new((), Play::with_seed(Mode::Eve, Some(5)).starting_at(299.0));
    for _ in 0..40 {
        h.frame(1.0 / 30.0);
    }
    assert_eq!(h.app.top_name(), "results");
    h.press(Key::Return);
    h.press(Key::Space);
    h.press(Key::Escape);
    assert_eq!(h.app.top_name(), "results");
    h.clear();
    h.press(Key::Down);
    assert!(said(&h).contains("points"), "{}", said(&h));
    for _ in 0..(30 * 2) {
        h.frame(1.0 / 30.0);
    }
    h.press(Key::Return);
    assert_eq!(h.app.top_name(), "play");
}

#[test]
fn practice_teaches_the_first_house_and_costs_nothing() {
    let probe = Probe::default();
    let mut h = Headless::new((), Play::with_seed(Mode::Practice, Some(9)).with_probe(probe.clone()));
    assert!(said(&h).contains("simulator"), "{}", said(&h));
    // The opening lesson holds the game still till you read through it.
    assert_eq!(h.app.top_name(), "lesson");
    for _ in 0..10 {
        if h.app.top_name() != "lesson" {
            break;
        }
        h.press(Key::Return);
        h.frame(1.0 / 30.0);
    }
    assert_eq!(h.app.top_name(), "play");
    // Dive straight into the treetops: practice says why, takes nothing.
    h.send(InputEvent::key(Key::Down));
    for _ in 0..(30 * 8) {
        h.frame(1.0 / 30.0);
    }
    h.send(InputEvent::key_up(Key::Down));
    assert!(said(&h).contains("treetops"), "{}", said(&h));
    assert_eq!(h.app.top_name(), "play");
}

#[test]
fn learn_game_sounds_plays_one_and_moving_on_stops_it() {
    let mut h = start();
    h.press(Key::Home);
    for _ in 0..3 {
        h.press(Key::Down);
    }
    assert!(said(&h).contains("Learn game sounds"), "{}", said(&h));
    h.press(Key::Return);
    h.press(Key::Return);
    assert_eq!(h.app.top_name(), "learn sounds group");
    h.clear();
    h.press(Key::Return);
    h.frame(1.0 / 30.0);
    let plays = |h: &Headless<ChristmasGame>| {
        h.sounds.calls().into_iter().filter(|c| matches!(c, Call::Play { key, .. } if key == "sfx/chimney")).count()
    };
    let stops = |h: &Headless<ChristmasGame>| h.sounds.calls().into_iter().filter(|c| matches!(c, Call::Stop { .. })).count();
    assert_eq!(plays(&h), 1);
    assert_eq!(stops(&h), 0);
    h.press(Key::Down);
    assert!(stops(&h) > 0, "the chimney kept going");
    h.press(Key::Escape);
    assert_eq!(h.app.top_name(), "learn sounds");
    h.press(Key::Escape);
    assert_eq!(h.app.top_name(), "title");
}

#[test]
fn page_up_and_down_change_the_music_on_the_title() {
    let mut h = start();
    let music = |h: &Headless<ChristmasGame>| h.app.ctx.volume_percent(hearken::Bus::MUSIC);
    let before = music(&h);
    h.clear();
    h.press(Key::PageDown);
    assert_eq!(music(&h), before - 10);
    assert_eq!(said(&h), format!("Music {} percent.", before - 10));
    h.press(Key::PageUp);
    assert_eq!(music(&h), before);
    assert_eq!(h.app.top_name(), "title");
}
