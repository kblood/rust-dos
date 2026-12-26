//! Builds every program for every target and packs it into `dist/<target>/<NAME>.EXE`.
use crate::{boot, names, pack, setup};
use sha2::{Digest, Sha256};
use std::path::Path;

pub struct Target {
    pub name: &'static str,
    /// Folder in `dist/`.
    pub folder: &'static str,
}
pub const TARGETS: [Target; 4] = [
    Target { name: "i586-dos", folder: "i586" },
    Target { name: "i386-486dx-dos", folder: "i486dx" },
    Target { name: "i386-486sx-dos", folder: "i486sx" },
    Target { name: "i386-dos", folder: "i386" },
];
pub struct Program {
    pub package: &'static str,
    pub exe: &'static str,
    pub workspace: &'static str,
}
#[rustfmt::skip]
pub const PROGRAMS: [Program; 9] = [
    Program { package: "hello-nostd", exe: "HELLO0", workspace: "examples" },
    Program { package: "hello", exe: "HELLO", workspace: "examples" },
    Program { package: "selftest", exe: "SELFTEST", workspace: "examples" },
    Program { package: "devices", exe: "DEVICES", workspace: "examples" },
    Program { package: "demo3d", exe: "DEMO3D", workspace: "examples" },
    Program { package: "modex", exe: "MODEX", workspace: "examples" },
    Program { package: "glide1", exe: "GLIDE1", workspace: "examples" },
    Program { package: "bevy-first", exe: "BEVY1", workspace: "bevy" },
    Program { package: "bevy-city", exe: "CITY", workspace: "bevy" },
];

/// Compiler flags every DOS program needs. The last one lets a program supply `getrandom`; see `bevy/dos-getrandom`.
pub fn rustflags(repo: &Path, tools: &Path) -> Vec<String> {
    let mut all = vec![format!("-Clink-arg=-T{}/targets/dos.ld", slashes(repo))];
    // DOS has one thread, so atomics become plain instructions, which a 386 needs.
    all.extend(["-Cpasses=lower-atomic".into(), "--cfg=getrandom_backend=\"custom\"".into()]);
    all.extend(names::flags(names::common(repo, tools)));
    all
}
pub fn slashes(p: &Path) -> String {
    p.display().to_string().replace('\\', "/")
}

/// Runs the pinned cargo for a DOS target. `words` is what follows `cargo build --release`.
pub fn cargo(repo: &Path, tools: &Path, target: &str, words: &[&str]) -> Result<(), String> {
    let mut c = setup::rust(tools, "cargo");
    c.args(["build", "--release"]).args(words);
    c.args(["--target", &format!("{}/targets/{target}.json", slashes(repo)), "-Zjson-target-spec"]);
    c.args(["-Zbuild-std=std,panic_abort", "-Zbuild-std-features=compiler-builtins-mem"]);
    c.env("RUSTC_BOOTSTRAP", "1")
        .env("CARGO_ENCODED_RUSTFLAGS", rustflags(repo, tools).join("\x1f"))
        .env("__CARGO_TESTS_ONLY_SRC_ROOT", tools.join("std-src/library"))
        // For programs that say what they were built for.
        .env("RUST_DOS_TARGET", target)
        .env("CARGO_TARGET_DIR", tools.join(format!("target-{target}")));
    if std::env::var_os("CARGO_BUILD_JOBS").is_none() {
        c.env("CARGO_BUILD_JOBS", "4");
    }
    // A C compiler found on the PC would make code for the PC. Without one, crates such as blake3 stay with Rust, and those that cannot say so.
    let cc = format!("CC_{}", target.replace('-', "_"));
    if std::env::var_os(&cc).is_none() {
        c.env(&cc, "no-c-compiler-for-dos");
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x4000); // below normal, and so are its children
    setup::done(&mut c)
}

/// `only`: names of targets or folders; empty means all. Works beside `dist/`, and touches that only when everything is
/// ready, one file at a time and never removing any: someone may be testing with it.
pub fn build(repo: &Path, tools: &Path, only: &[&str]) -> Result<(), String> {
    // A std from before the last change of its overlay would not fit the runtime.
    setup::library_for_dos(repo, tools)?;
    let dist = tools.join("dist");
    let _ = std::fs::remove_dir_all(&dist);
    copy(&repo.join("dist"), &dist)?;
    let targets = TARGETS.iter().filter(|t| only.is_empty() || only.contains(&t.name) || only.contains(&t.folder));
    for t in targets {
        let out = tools.join(format!("target-{0}/{0}/release", t.name));
        let elf = |p: &Program| out.join(p.package).with_extension("elf");
        // cargo does not see a change of the linker script.
        let time = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        for p in PROGRAMS.iter().filter(|p| time(&elf(p)) < time(&repo.join("targets/dos.ld"))) {
            let _ = std::fs::remove_file(elf(p));
        }
        for workspace in ["examples", "bevy"] {
            println!("== {} for {}", workspace, t.name);
            let manifest = format!("{}/{workspace}/Cargo.toml", slashes(repo));
            let mut words = vec!["--locked", "--manifest-path", &manifest];
            for p in PROGRAMS.iter().filter(|p| p.workspace == workspace) {
                words.extend(["-p", p.package]);
            }
            cargo(repo, tools, t.name, &words)?;
        }
        let folder = dist.join(t.folder);
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        for p in &PROGRAMS {
            let exe = folder.join(p.exe).with_extension("EXE");
            println!("{}/{}.EXE: {} bytes", t.folder, p.exe, pack::pack(&elf(p), &setup::stub(tools), &exe)?);
            names::check(&exe, names::common(repo, tools).into_iter().map(|(folder, _)| folder))?;
        }
    }
    notes(repo, &dist)?;
    boot::image(repo, tools, &dist, None, &[], &dist.join("rust-dos.vhd"))?;
    copy(&dist, &repo.join("dist"))
}

/// Copies a folder over another. Each file appears whole, by renaming. Files that are equal stay untouched.
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    std::fs::create_dir_all(to).map_err(|e| err(to, e))?;
    let Ok(entries) = std::fs::read_dir(from) else { return Ok(()) };
    for entry in entries {
        let (path, name) = entry.map(|e| (e.path(), e.file_name())).map_err(|e| err(from, e))?;
        let (target, new) = (to.join(&name), to.join("NEW.TMP"));
        if path.is_dir() {
            copy(&path, &target)?;
        } else if std::fs::read(&path).ok() != std::fs::read(&target).ok() {
            std::fs::copy(&path, &new).and_then(|_| std::fs::rename(&new, &target)).map_err(|e| err(&target, e))?;
        }
    }
    Ok(())
}

/// Licence texts and checksums that belong to the programs.
fn notes(repo: &Path, dist: &Path) -> Result<(), String> {
    let err = |e: std::io::Error| format!("{}: {e}", dist.display());
    let texts = [
        ("tools/dist/README.TXT", "README.TXT"),
        ("tools/dist/CWSDPMI.TXT", "CWSDPMI.TXT"),
        ("LICENSE-MIT", "MIT.TXT"),
        ("LICENSE-APACHE", "APACHE.TXT"),
    ];
    for (from, to) in texts {
        // DOS ends lines with both characters.
        let text = std::fs::read_to_string(repo.join(from)).map_err(err)?.replace("\r\n", "\n").replace('\n', "\r\n");
        std::fs::write(dist.join(to), text).map_err(err)?;
    }
    let mut sums = String::new();
    for t in &TARGETS {
        for p in &PROGRAMS {
            let name = format!("{}/{}.EXE", t.folder, p.exe);
            if let Ok(bytes) = std::fs::read(dist.join(&name)) {
                let sum: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
                sums += &format!("{sum}  {name}\n");
            }
        }
    }
    std::fs::write(dist.join("SHA256.TXT"), sums).map_err(err)
}

/// Some build scripts, blake3's for one, know the processor only by the first word of the target's name.
#[test]
fn build_scripts_know_the_processor() {
    let known = ["i386", "i586", "i686"];
    assert!(TARGETS.iter().all(|t| t.name.split('-').next().is_some_and(|first| known.contains(&first))));
}
