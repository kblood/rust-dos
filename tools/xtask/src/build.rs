//! Builds every program for every target and packs it into `dist/<target>/<NAME>.EXE`.
use crate::{disk, pack, setup};
use sha2::{Digest, Sha256};
use std::path::Path;

pub struct Target {
    pub name: &'static str,
    /// Folder in `dist/`.
    pub folder: &'static str,
}
pub const TARGETS: [Target; 3] = [
    Target { name: "i586-dos", folder: "i586" },
    Target { name: "i486sx-dos", folder: "i486sx" },
    Target { name: "i386-dos", folder: "i386" },
];
pub struct Program {
    pub package: &'static str,
    pub exe: &'static str,
    pub workspace: &'static str,
}
#[rustfmt::skip]
pub const PROGRAMS: [Program; 7] = [
    Program { package: "hello-nostd", exe: "HELLO0", workspace: "examples" },
    Program { package: "hello", exe: "HELLO", workspace: "examples" },
    Program { package: "selftest", exe: "SELFTEST", workspace: "examples" },
    Program { package: "devices", exe: "DEVICES", workspace: "examples" },
    Program { package: "demo3d", exe: "DEMO3D", workspace: "examples" },
    Program { package: "bevy-first", exe: "BEVY1", workspace: "bevy" },
    Program { package: "bevy-city", exe: "CITY", workspace: "bevy" },
];

/// Compiler flags every DOS program needs. The last one lets a program supply `getrandom`; see `bevy/dos-getrandom`.
pub fn rustflags(repo: &Path) -> String {
    // DOS has one thread, so atomics become plain instructions, which a 386 needs.
    format!("-Clink-arg=-T{}/targets/dos.ld -Cpasses=lower-atomic --cfg getrandom_backend=\"custom\"", slashes(repo))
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
        .env("RUSTFLAGS", rustflags(repo))
        .env("__CARGO_TESTS_ONLY_SRC_ROOT", tools.join("std-src/library"))
        .env("CARGO_TARGET_DIR", tools.join(format!("target-{target}")));
    if std::env::var_os("CARGO_BUILD_JOBS").is_none() {
        c.env("CARGO_BUILD_JOBS", "4");
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x4000); // below normal, and so are its children
    setup::done(&mut c)
}

/// `only`: names of targets or folders; empty means all.
pub fn build(repo: &Path, tools: &Path, only: &[&str]) -> Result<(), String> {
    let dist = repo.join("dist");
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
        }
    }
    notes(repo, &dist)?;
    // Everything as a drive for ao486 or QEMU.
    disk::image(&dist, &dist.join("rust-dos.vhd")).map(|_| ())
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
