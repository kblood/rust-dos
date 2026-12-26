//! `dos-ship <folder of the game> <PROGRAM.COM> [host.exe licence.doc]`: without the last two CWSDPMI, as it lies in `../cwsdpmi`.

use std::{env, path::Path, process::exit};

fn main() {
    let words: Vec<String> = env::args().skip(1).collect();
    let ours = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cwsdpmi");
    let done = match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [folder, program] => dos_ship::ship(Path::new(folder), &ours.join("CWSDPMI.EXE"), &ours.join("CWSDPMI.DOC"), dos_ship::HOST_NAME, program),
        [folder, program, host, licence] => {
            let name = Path::new(host).file_name().unwrap_or_default().to_string_lossy().to_uppercase();
            dos_ship::ship(Path::new(folder), Path::new(host), Path::new(licence), &name, program)
        }
        _ => Err("dos-ship <folder of the game> <PROGRAM.COM> [host.exe licence.doc]".into()),
    };
    match done {
        Ok(said) => println!("{said}"),
        Err(e) => {
            eprintln!("dos-ship: {e}");
            exit(1)
        }
    }
}
