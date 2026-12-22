//! The whole game on DOS: its rules unchanged, the picture from the renderer that our old machines share.
//!
//! `OPENCITY [seconds N] [seed N] [low] [every N] [blind] [log FILE]`. For now a bot plays. The assets are in GAME.DAT beside
//! the program; `every 3` draws after each third step of the rules, `blind` draws nothing. The same program runs on a PC,
//! without a screen, to compare the outcome.
mod draw;
#[path = "../../../opencity/amiga/bevy/play/src/gather.rs"]
mod gather;

use bevy::prelude::*;
#[cfg(target_os = "dos")]
use dos_getrandom as _;
use oc_economy::plugin::MostParked;
use oc_people::plugin::MostPeople;
use oc_traffic::plugin::MostDriving;
use opencity_bevy::{bot, faults, game, headless, start};
use std::{process::ExitCode, time::Instant};

/// Memory taken from the machine so far, and what is still free, in KB.
pub fn memory() -> [usize; 2] {
    #[cfg(target_os = "dos")]
    return [dos_rt::heap::taken(), dos_rt::dpmi::free_memory() as usize].map(|n| n >> 10);
    #[cfg(not(target_os = "dos"))]
    [0; 2]
}

fn main() -> ExitCode {
    let begin = Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |word: &str| args.iter().any(|a| a.eq_ignore_ascii_case(word));
    let after = |word: &str| args.iter().position(|a| a.eq_ignore_ascii_case(word)).and_then(|i| args.get(i + 1));
    let number = |word: &str, other: f32| after(word).and_then(|n| n.parse().ok()).unwrap_or(other);
    let mut log = draw::Log::new(after("log").map(String::as_str));
    log.line(format!("program=OPENCITY\nstart_memory_kb={:?}", memory()));

    #[cfg(target_os = "dos")]
    {
        dos_rt::threads::in_turn(true);
        if let Err(e) = dos_rt::archive::mount(b"GAME.DAT", b"ASSETS") {
            eprintln!("GAME.DAT with the game's files is missing ({e:?}).");
            return ExitCode::from(2);
        }
    }
    let assets = match game::find_assets() {
        Ok(path) => path,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let (seconds, seed) = (number("seconds", 10.0), number("seed", 2.0) as u64);
    let mut app = App::new();
    app.set_error_handler(faults::handle);
    start::add_bare(&mut app, &assets, 1);
    log.line(format!("bevy_ms={} memory_kb={:?}", begin.elapsed().as_millis(), memory()));
    start::add_game(&mut app, &assets, true, true);
    log.line(format!("game_ms={} memory_kb={:?}", begin.elapsed().as_millis(), memory()));
    // No limit in real time: an old machine may take hours.
    app.add_plugins((bot::BotPlugin { seed }, headless::HeadlessPlugin { seconds, seed, fps: 30.0, limit: 1e6, out: None }));
    if has("low") {
        app.insert_resource(MostDriving(10)).insert_resource(MostParked(30)).insert_resource(MostPeople(32.0));
    }
    match draw::Picture::new(has("low"), if has("blind") { 0 } else { number("every", 1.0) as u32 }, log, begin) {
        Ok(picture) => app.insert_resource(picture),
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    app.init_non_send::<draw::Shown>().add_systems(PostUpdate, gather::dress).add_systems(Last, (draw::draw, draw::report).chain());
    match app.run() {
        AppExit::Success => ExitCode::SUCCESS,
        AppExit::Error(code) => ExitCode::from(code.get()),
    }
}
