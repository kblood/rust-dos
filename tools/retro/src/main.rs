//! `<folder of the game> <folder for the result> [--cpu i586|i486dx|i486sx|i386] [--disk] [--test]`: see bevy-retro's PLATFORM.md.
use std::path::Path;
use xtask::{boot, game, setup};

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let (mut folders, mut cpu, mut disk, mut test) = (Vec::new(), "i586", false, false);
    let mut rest = words.iter().map(String::as_str);
    while let Some(word) = rest.next() {
        match word {
            "--cpu" => cpu = rest.next().unwrap_or(""),
            "--disk" => disk = true,
            "--test" => test = true,
            _ => folders.push(word),
        }
    }
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap();
    let tools = setup::tools_dir(repo);
    let result = match folders[..] {
        [from, to] => game::build(repo, &tools, Path::new(from), Path::new(to), cpu).and_then(|exe| {
            if disk {
                let image = exe.with_extension("VHD");
                println!("{}: {} bytes, starts FreeDOS and the game", image.display(), boot::game(repo, &tools, &exe, &image)?);
            }
            if test { game::test(&tools, &exe) } else { Ok(()) }
        }),
        _ => Err("usage: <folder of the game> <folder for the result> [--cpu i586|i486dx|i486sx|i386] [--disk] [--test]".into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
