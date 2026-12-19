use substitute_santa::play::{Play, Probe, Stage};
use substitute_santa::{ChristmasGame, Mode, Title};
use hearken::{Call, ControllerAxis, ControllerButton, Headless, InputEvent, Key};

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

fn tap(h: &mut Headless<ChristmasGame>, b: ControllerButton) {
    h.send(InputEvent::button(b));
    h.frame(1.0 / 30.0);
    h.send(InputEvent::button_up(b));
    h.frame(1.0 / 30.0);
}

/// Words only a keyboard player can use.
fn keyboard_talk(text: &str) -> Option<&'static str> {
    ["arrow", "Enter", "Escape", "Space", "Shift", "F1", "Hold Z", "hold Z"].into_iter().find(|k| text.contains(k))
}

#[test]
fn on_a_controller_the_hints_name_the_controller() {
    use ControllerButton as B;
    let mut h = Headless::new((), Title::new());
    h.connect_pad();
    tap(&mut h, B::B); // out of Santa's text
    assert_eq!(h.app.top_name(), "title");
    h.clear();

    // Santa's text again, the help, and a group of sounds.
    h.press(Key::Home);
    for _ in 0..5 {
        tap(&mut h, B::DPadDown);
    }
    h.clear();
    tap(&mut h, B::A);
    assert_eq!(h.app.top_name(), "intro");
    assert!(said(&h).contains("D-pad down or the A button reads the next line"), "{}", said(&h));
    tap(&mut h, B::B);
    tap(&mut h, B::DPadDown);
    tap(&mut h, B::DPadDown);
    tap(&mut h, B::A);
    assert_eq!(h.app.top_name(), "help");
    assert!(said(&h).contains("The B button gets you out"), "{}", said(&h));
    assert_eq!(keyboard_talk(&said(&h)), None, "{}", said(&h));
    tap(&mut h, B::B);

    // Practice, through its lessons, braking lesson and all.
    let mut h = Headless::new((), Play::with_seed(Mode::Practice, Some(7)));
    h.connect_pad();
    tap(&mut h, B::DPadUp);
    h.clear();
    let mut all = String::new();
    for i in 0..(60 * 30) {
        if h.app.top_name() == "lesson" {
            h.frame(1.0 / 30.0);
            tap(&mut h, B::DPadDown);
            // Hushing the screen reader doesn't make it the keyboard.
            h.send(InputEvent::key(Key::LCtrl));
            h.send(InputEvent::key_up(Key::LCtrl));
            tap(&mut h, B::A);
        }
        // Around and around, so it passes the house sooner or later.
        let x = if i % 300 < 60 { i16::MAX } else { 0 };
        h.send(InputEvent::axis(ControllerAxis::LeftX, x));
        h.frame(1.0 / 30.0);
        all.push_str(&said(&h));
        h.clear();
    }
    assert!(all.contains("Press the A button to keep going"), "{all}");
    assert_eq!(keyboard_talk(&all), None, "{all}");
}

/// The results, read on a controller and then on the keyboard.
#[test]
fn the_results_follow_what_youre_holding() {
    let mut h = Headless::new((), Play::with_seed(Mode::Eve, Some(5)).starting_at(298.0));
    h.connect_pad();
    tap(&mut h, ControllerButton::DPadUp);
    for _ in 0..90 {
        h.frame(1.0 / 30.0);
    }
    assert_eq!(h.app.top_name(), "results");
    assert!(said(&h).contains("The A button plays Timed mode again. The B button goes back"), "{}", said(&h));
    h.clear();
    h.press(Key::Down);
    assert!(said(&h).contains("Enter plays Timed mode again. Escape goes back"), "{}", said(&h));
}

/// Left and a bit down on the stick turns you and leaves your height alone,
/// and down and a bit left only dives.
#[test]
fn a_push_thats_a_little_off_straight_goes_one_way() {
    let fly = |x: f64, y: f64| {
        let probe = Probe::default();
        let mut h = Headless::new((), Play::with_seed(Mode::Endless, Some(42)).with_probe(probe.clone()));
        h.connect_pad();
        h.frame(1.0 / 30.0);
        let before = probe.borrow().clone();
        h.send(InputEvent::axis(ControllerAxis::LeftX, (x * 32767.0) as i16));
        h.send(InputEvent::axis(ControllerAxis::LeftY, (y * 32767.0) as i16));
        for _ in 0..15 {
            h.frame(1.0 / 30.0);
        }
        let after = probe.borrow().clone();
        (after.bearing - before.bearing, after.above_roof - before.above_roof)
    };
    // SDL's Y grows downward: 20 degrees below straight left.
    let (turned, height) = fly(-0.94, 0.34);
    assert!(turned.abs() > 10.0 && height.abs() < 0.01, "turned {turned}, height {height}");
    let (_, straight) = fly(0.0, 0.94);
    let (_, off) = fly(-0.34, 0.94);
    assert!(straight < -3.0 && (straight - off).abs() < 0.01, "{straight} {off}");
    // A worn stick that rests a little off the middle does nothing.
    let (_, rest) = fly(0.15, 0.15);
    assert!(rest.abs() < 0.01, "{rest}");
    // A real diagonal does both.
    let (turned, height) = fly(-0.7, 0.7);
    assert!(turned.abs() > 10.0 && height < -2.0, "turned {turned}, height {height}");
}

/// Not braking over their yard gets you told, by name.
#[test]
fn the_first_yards_remind_you_to_hold_the_brake() {
    for braking in [false, true] {
        let probe = Probe::default();
        let mut h = Headless::new((), Play::with_seed(Mode::Endless, Some(42)).with_probe(probe.clone()));
        for _ in 0..(40 * 30) {
            let p = probe.borrow().clone();
            for (k, on) in [(Key::Left, p.bearing < -4.0), (Key::Right, p.bearing > 4.0), (Key::Z, braking && p.distance < 80.0)] {
                h.send(if on { InputEvent::key(k) } else { InputEvent::key_up(k) });
            }
            h.frame(1.0 / 30.0);
            if said(&h).contains("' yard.") {
                break;
            }
        }
        assert!(said(&h).contains("' yard."), "{}", said(&h));
        assert_eq!(said(&h).contains("Hold Z till you land"), !braking, "{}", said(&h));
    }
}

/// Practice, for somebody who can't make anything of the pings or the
/// panning: once they're near the house, Santa's words alone, half a second
/// late, get them down.
#[test]
fn santas_words_alone_land_you_in_practice() {
    for seed in 1..=20 {
        let probe = Probe::default();
        let mut h = Headless::new((), Play::with_seed(Mode::Practice, Some(seed)).with_probe(probe.clone()));
        let dt = 1.0 / 30.0;
        let mut order = String::new();
        let mut coming: Vec<(u32, String)> = Vec::new();
        let mut landed = None;
        let mut log = String::new();
        for i in 0..(90 * 30) {
            if h.app.top_name() == "lesson" {
                h.press(Key::Space);
                h.send(InputEvent::key_up(Key::Space));
            }
            let p = probe.borrow().clone();
            if p.stage != Some(Stage::Flying) {
                landed = Some(i);
                break;
            }
            for line in h.spoken() {
                let call = ["Too low", "Turn", "A little", "Come down", "Perfect", "Straight", "Missed"].iter().any(|w| line.starts_with(w));
                if call {
                    log.push_str(&format!("{:.1}s {:.0}m {line}\n", i as f64 * dt, p.distance));
                    coming.push((i + 15, line));
                }
            }
            h.clear();
            while coming.first().is_some_and(|(at, _)| *at <= i) {
                order = coming.remove(0).1;
            }
            let (left, right, up, down) = if p.distance > 110.0 {
                order.clear();
                (p.bearing < -5.0, p.bearing > 5.0, false, false)
            } else {
                (
                    order.contains("left"),
                    order.contains("right"),
                    order.contains("climb"),
                    order.contains("Come down"),
                )
            };
            for (k, on) in [(Key::Left, left), (Key::Right, right), (Key::Up, up), (Key::Down, down)] {
                h.send(if on { InputEvent::key(k) } else { InputEvent::key_up(k) });
            }
            h.frame(dt);
        }
        assert!(landed.is_some(), "seed {seed} never landed:\n{log}");
        println!("seed {seed}: landed at {:.0}s", landed.unwrap() as f64 * dt);
    }
}

/// Over the top: practice says why, with how far off you were, and then
/// talks you down. A real night only says you missed.
#[test]
fn flying_over_the_top_gets_the_reason_in_practice_only() {
    for mode in [Mode::Practice, Mode::Endless] {
        let probe = Probe::default();
        let mut h = Headless::new((), Play::with_seed(mode, Some(42)).with_probe(probe.clone()));
        let mut text = String::new();
        let mut near = false;
        for _ in 0..(60 * 30) {
            if h.app.top_name() == "lesson" {
                text.push_str(&said(&h));
                h.clear();
                h.press(Key::Space);
                h.send(InputEvent::key_up(Key::Space));
            }
            let p = probe.borrow().clone();
            near |= p.distance < 25.0;
            for (k, on) in [(Key::Left, p.bearing < -4.0 && !near), (Key::Right, p.bearing > 4.0 && !near)] {
                h.send(if on { InputEvent::key(k) } else { InputEvent::key_up(k) });
            }
            h.frame(1.0 / 30.0);
            text.push_str(&said(&h));
            h.clear();
            if text.contains("Missed it") {
                break;
            }
        }
        if mode == Mode::Practice {
            assert!(text.contains("You were about ") && text.contains(" meters too high"), "{text}");
            assert!(text.contains("Come down, "), "{text}");
        } else {
            assert!(text.contains("Missed it. Turn around and come back."), "{text}");
            assert!(!text.contains("Come down"), "{text}");
        }
    }
}
