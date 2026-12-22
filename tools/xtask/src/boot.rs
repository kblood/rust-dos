//! `dist/rust-dos.vhd`: a hard disk that starts FreeDOS, runs the programs as `JOB.BAT` says and keeps what they print.
//! For a PC core of the MiSTer or an emulator. FreeDOS is a set of programs beside ours; nothing of it is linked to them.
use crate::{disk, setup};
use std::path::Path;

/// From the boot floppy of FreeDOS 1.4.
const SYSTEM: [(&str, &str); 4] = [
    ("KERNEL.SYS", "KERNEL.SYS"),
    ("FREEDOS/BIN/COMMAND.COM", "COMMAND.COM"),
    ("FREEDOS/BIN/MEM.EXE", "MEM.EXE"),
    ("FREEDOS/BIN/FDAPM.COM", "FDAPM.COM"),
];
const OURS: [&str; 5] = ["FDCONFIG.SYS", "AUTOEXEC.BAT", "JOB.BAT", "T.BAT", "FREEDOS.TXT"];

/// DOS ends lines with both characters.
pub fn dos_text(from: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(from).map_err(|e| format!("{}: {e}", from.display()))?;
    Ok(text.replace("\r\n", "\n").replace('\n', "\r\n"))
}

/// What it takes to start.
fn system(tools: &Path, stage: &Path) -> Result<(), String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let floppy = setup::freedos(tools)?;
    let files = disk::files(&std::fs::read(&floppy).map_err(|e| err(&floppy, e))?)?;
    for (from, to) in SYSTEM {
        let (_, contents) = files.iter().find(|(name, _)| name == from).ok_or(format!("{from} is not on the FreeDOS floppy"))?;
        std::fs::write(stage.join(to), contents).map_err(|e| err(stage, e))?;
    }
    Ok(())
}

/// A disk that starts FreeDOS and then this program, with everything that lies beside it.
pub fn game(repo: &Path, tools: &Path, exe: &Path, out: &Path) -> Result<usize, String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let stage = tools.join("run/boot-game");
    if stage.exists() {
        std::fs::remove_dir_all(&stage).map_err(|e| err(&stage, e))?;
    }
    std::fs::create_dir_all(&stage).map_err(|e| err(&stage, e))?;
    system(tools, &stage)?;
    let folder = exe.parent().ok_or("no folder")?;
    let beside = std::fs::read_dir(folder).map_err(|e| err(folder, e))?.filter_map(|f| Some(f.ok()?.path()));
    let beside = beside.filter(|f| f.is_file() && f.extension().is_none_or(|e| !e.eq_ignore_ascii_case("vhd")));
    let boot = repo.join("tools/boot");
    for from in beside {
        let to = stage.join(from.file_name().ok_or("no name")?);
        std::fs::copy(&from, to).map_err(|e| err(&from, e))?;
    }
    for name in ["FDCONFIG.SYS", "FREEDOS.TXT"] {
        std::fs::write(stage.join(name), dos_text(&boot.join(name))?).map_err(|e| err(&stage, e))?;
    }
    // A game can be played without a mouse.
    let mouse = setup::mouse(tools).and_then(|from| std::fs::copy(&from, stage.join("CTMOUSE.EXE")).map_err(|e| err(&from, e)));
    if let Err(e) = &mouse {
        println!("no mouse driver on the disk: {e}");
    }
    let mouse = if mouse.is_ok() { "CTMOUSE\r\n" } else { "" };
    let name = exe.file_name().ok_or("no name")?.to_string_lossy();
    let start = format!("@echo off\r\nset PATH=C:\\\r\nset STDERR=OUT\r\nC:\r\ncd \\\r\n{mouse}{name}\r\n");
    std::fs::write(stage.join("AUTOEXEC.BAT"), start).map_err(|e| err(&stage, e))?;
    disk::image(&stage, out)
}

/// `dist`: the programs. `job`: takes the place of our own `JOB.BAT`. `with`: more files for the root folder.
pub fn image(repo: &Path, tools: &Path, dist: &Path, job: Option<&Path>, with: &[&str], out: &Path) -> Result<usize, String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let stage = tools.join("run/boot");
    if stage.exists() {
        std::fs::remove_dir_all(&stage).map_err(|e| err(&stage, e))?;
    }
    let copy = |from: &Path, to: &Path| std::fs::copy(from, to).map(drop).map_err(|e| err(from, e));
    // An empty folder for the results.
    std::fs::create_dir_all(stage.join("OUT")).map_err(|e| err(&stage, e))?;
    system(tools, &stage)?;
    for name in OURS {
        let from = repo.join("tools/boot").join(name);
        let from = job.filter(|_| name == "JOB.BAT").unwrap_or(&from);
        std::fs::write(stage.join(name), dos_text(from)?).map_err(|e| err(&stage, e))?;
    }
    for name in with {
        let from = Path::new(name);
        copy(from, &stage.join(from.file_name().ok_or(format!("{name}: not a file"))?))?;
    }
    for entry in std::fs::read_dir(dist).map_err(|e| err(dist, e))?.filter_map(Result::ok) {
        let (from, to) = (entry.path(), stage.join(entry.file_name()));
        if from.is_dir() {
            std::fs::create_dir_all(&to).map_err(|e| err(&to, e))?;
            for file in std::fs::read_dir(&from).map_err(|e| err(&from, e))?.filter_map(Result::ok) {
                copy(&file.path(), &to.join(file.file_name()))?;
            }
        } else if from.extension().is_some_and(|e| e == "TXT") {
            copy(&from, &to)?;
        }
    }
    disk::image(&stage, out)
}
