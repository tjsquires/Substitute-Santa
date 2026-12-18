#![cfg_attr(windows, windows_subsystem = "windows")]
//! `substitute-santa`: the game's entry point.

fn main() {
    substitute_santa::keyhook::start();
    std::process::exit(hearken::run::<substitute_santa::ChristmasGame>((), || {
        Box::new(substitute_santa::Title::new())
    }));
}
