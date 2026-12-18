#![cfg_attr(windows, windows_subsystem = "windows")]
//! `christmas`: the game's entry point.

fn main() {
    christmas::keyhook::start();
    std::process::exit(hearken::run::<christmas::ChristmasGame>((), || {
        Box::new(christmas::Title::new())
    }));
}
