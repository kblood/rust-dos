//! A game made with bevy-retro, from its folder to a folder for a DOS disk.
use crate::{archive, boot, build, pack, run, setup};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What stands in the game's Cargo.toml, as far as it matters here.
struct Game {
    package: String,
    /// At most eight characters.
    exe: String,
}

/// Finds `name` in `[package]` and `exe` in `[package.metadata.retro]`.
fn read(manifest: &Path) -> Result<Game, String> {
    let text = std::fs::read_to_string(manifest).map_err(|e| format!("{}: {e}", manifest.display()))?;
    let mut section = "";
    let (mut package, mut exe) = (None, None);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line;
        } else if let Some((key, value)) = line.split_once('=') {
            let value = value.split('#').next().unwrap_or("").trim().trim_matches('"').to_string();
            match (section, key.trim()) {
                ("[package]", "name") => package = Some(value),
                ("[package.metadata.retro]", "exe") => exe = Some(value),
                _ => {}
            }
        }
    }
    let package = package.ok_or(format!("{}: no name in [package]", manifest.display()))?;
    let short = |s: &str| s.chars().filter(char::is_ascii_alphanumeric).take(8).collect::<String>().to_ascii_uppercase();
    Ok(Game { exe: short(exe.as_deref().unwrap_or(&package)), package })
}

/// The lock file of the game's workspace. It belongs to the PC's build and is only read here: other builds may be using it.
fn lock(tools: &Path, manifest: &str) -> Result<PathBuf, String> {
    let o = setup::rust(tools, "cargo")
        .args(["locate-project", "--workspace", "--message-format", "plain", "--manifest-path", manifest])
        .output()
        .map_err(|e| e.to_string())?;
    let root = PathBuf::from(String::from_utf8_lossy(&o.stdout).trim());
    if o.status.success() { Ok(root.with_file_name("Cargo.lock")) } else { Err(String::from_utf8_lossy(&o.stderr).into_owned()) }
}

/// A lock file without the back end of the PC. It has the same name and version as ours, so cargo would first try to keep it.
fn without_machine(lock: &str) -> String {
    let lock = lock.replace("\r\n", "\n");
    let keep = |part: &&str| !part.starts_with("name = \"retro-machine\"\n");
    lock.split("[[package]]\n").filter(keep).collect::<Vec<_>>().join("[[package]]\n")
}

/// `cpu`: `i586`, `i486dx`, `i486sx` or `i386`. Returns the program.
pub fn build(repo: &Path, tools: &Path, folder: &Path, out: &Path, cpu: &str) -> Result<PathBuf, String> {
    let target = build::TARGETS.iter().find(|t| t.folder == cpu).ok_or(format!("--cpu {cpu}: there are i586, i486dx, i486sx and i386"))?;
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    setup::setup(repo, tools)?;
    let folder = std::path::absolute(folder).map_err(|e| err(folder, e))?;
    let manifest = folder.join("Cargo.toml");
    let game = read(&manifest)?;
    let manifest = build::slashes(&manifest);
    let lock = lock(tools, &manifest)?;
    // Our own copy. cargo insists on the name.
    let ours = tools.join("lock").join(format!("{}-{cpu}", game.package)).join("Cargo.lock");
    std::fs::create_dir_all(ours.parent().unwrap()).map_err(|e| err(&ours, e))?;
    match std::fs::read_to_string(&lock) {
        Ok(text) => std::fs::write(&ours, without_machine(&text)).map_err(|e| err(&ours, e))?,
        Err(_) => _ = std::fs::remove_file(&ours),
    }
    let ours = format!("resolver.lockfile-path=\"{}\"", build::slashes(&ours));
    let machine = format!("patch.crates-io.retro-machine.path=\"{}/crates/retro-dos\"", build::slashes(repo));
    // cargo does not see a change of the linker script.
    let elf = tools.join(format!("target-{0}/{0}/release/{1}.elf", target.name, game.package));
    let time = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if time(&elf) < time(&repo.join("targets/dos.ld")) {
        _ = std::fs::remove_file(&elf);
    }
    build::cargo(repo, tools, target.name, &["--manifest-path", &manifest, "-p", &game.package, "--config", &machine, "--config", &ours])?;

    std::fs::create_dir_all(out).map_err(|e| err(out, e))?;
    let exe = out.join(&game.exe).with_extension("EXE");
    println!("{}: {} bytes", exe.display(), pack::pack(&elf, &setup::stub(tools), &exe)?);
    let assets = folder.join("assets");
    if assets.is_dir() {
        let file = out.join("ASSETS.DAT");
        let (files, bytes) = archive::pack(&assets, &file, &[])?;
        println!("{}: {files} files, {bytes} bytes", file.display());
    }
    // The DPMI host in the program asks for this.
    let (text, note) = (repo.join("tools/dist/CWSDPMI.TXT"), out.join("CWSDPMI.TXT"));
    std::fs::write(&note, boot::dos_text(&text)?).map_err(|e| err(&note, e))?;
    println!("{}", note.display());
    Ok(exe)
}

/// Thirty pictures in the emulator, without window or sound.
pub fn test(tools: &Path, exe: &Path) -> Result<(), String> {
    let mut files = vec![exe.to_path_buf()];
    files.extend(Some(exe.with_file_name("ASSETS.DAT")).filter(|f| f.exists()));
    let name = exe.file_stem().unwrap_or_default().to_string_lossy();
    let dir = run::stage(&tools.join("run"), &name, &files)?;
    let o = run::dosbox(&setup::dosbox(tools), &dir, &format!("{name}.EXE --frames 30 --check"), &run::Machine::default(), Duration::from_secs(120))?;
    print!("{}", o.text);
    match o.code {
        Some(0) => Ok(()),
        Some(code) => Err(format!("{name}.EXE ended with {code}")),
        None => Err(format!("{name}.EXE did not end in two minutes")),
    }
}

#[test]
fn the_machine_leaves_the_lock_file() {
    let lock = "version = 4\n\n[[package]]\nname = \"a\"\n\n[[package]]\nname = \"retro-machine\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"z\"\n";
    assert_eq!(without_machine(lock), "version = 4\n\n[[package]]\nname = \"a\"\n\n[[package]]\nname = \"z\"\n");
}
