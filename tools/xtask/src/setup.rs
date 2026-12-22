//! Fetches everything the build needs into one folder. Nothing is installed and no global setting changes.
use crate::stdsrc;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const RUST: &str = "1.99.0";

struct Download {
    name: &'static str,
    /// The first address that delivers the right file wins.
    from: &'static [&'static str],
    sha256: &'static str,
}
const CWSDPMI: Download = Download {
    name: "csdpmi7b",
    from: &["https://sandmann.dotster.com/cwsdpmi/csdpmi7b.zip", "https://www.delorie.com/pub/djgpp/current/v2misc/csdpmi7b.zip"],
    sha256: "deacda0488e1cdd7c4a9f32fab45662b34c0ed6b2d7d4d13bc07041b62004a8c",
};
const DOSBOX_X: Download = Download {
    name: "dosbox-x",
    from: &["https://github.com/joncampbell123/dosbox-x/releases/download/dosbox-x-v2026.12.01/dosbox-x-vsbuild-win64-2026.12.01-portable.zip"],
    sha256: "631ec7d088e60695bedf567b02d586fc0d8217b6b144588a3992064200141ab6",
};
const FREEDOS: Download = Download {
    name: "freedos14",
    from: &["https://www.ibiblio.org/pub/micro/pc-stuff/freedos/files/distributions/1.4/FD14-FloppyEdition.zip"],
    sha256: "45b1fa7c52dd996c3bfa5e352ffcd410781b952a6ad629f15a4c9ec4bbaefc5a",
};

/// CuteMouse 2.1, the mouse driver of FreeDOS 1.4.
const CTMOUSE: Download = Download {
    name: "ctmouse",
    from: &["https://www.ibiblio.org/pub/micro/pc-stuff/freedos/files/repositories/1.4/base/ctmouse.zip"],
    sha256: "fd47069fb3d9559604dcaef34ca4f3705a7f2f2cff3e4b205e361b79f10a8200",
};

/// `RUST_DOS_TOOLS`, else the path in `tools-dir.txt`, else `.tools` in the repository.
pub fn tools_dir(repo: &Path) -> PathBuf {
    let named = std::env::var("RUST_DOS_TOOLS").ok().or_else(|| std::fs::read_to_string(repo.join("tools-dir.txt")).ok());
    match named.as_deref().map(str::trim) {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        _ => repo.join(".tools"),
    }
}

pub fn stub(tools: &Path) -> PathBuf {
    tools.join("emu/csdpmi7b/bin/CWSDSTUB.EXE")
}
/// The boot floppy of FreeDOS, fetched when first asked for.
pub fn freedos(tools: &Path) -> Result<PathBuf, String> {
    fetch(&FREEDOS, tools)?;
    Ok(tools.join("emu/freedos14/144m/x86BOOT.img"))
}
/// A mouse driver for DOS, fetched when first asked for.
pub fn mouse(tools: &Path) -> Result<PathBuf, String> {
    fetch(&CTMOUSE, tools)?;
    Ok(tools.join("emu/ctmouse/BIN/CTMOUSE.EXE"))
}
/// The portable build on Windows; elsewhere whatever `dosbox-x` is on the path.
pub fn dosbox(tools: &Path) -> PathBuf {
    if cfg!(windows) { tools.join("emu/dosbox-x/bin/x64/Release SDL2/dosbox-x.exe") } else { "dosbox-x".into() }
}

/// From the path, or from where its installer puts it.
fn rustup() -> PathBuf {
    let name = format!("rustup{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let home = std::env::home_dir().unwrap_or_default().join(".cargo/bin");
    std::env::split_paths(&path).chain([home]).map(|p| p.join(&name)).find(|p| p.is_file()).unwrap_or(name.into())
}

/// A command of the pinned Rust in the tools folder.
pub fn rust(tools: &Path, program: &str) -> Command {
    let mut c = Command::new(rustup());
    c.env("RUSTUP_HOME", tools.join("rustup")).env("CARGO_HOME", tools.join("cargo"));
    // The settings of the cargo that runs xtask are not for the inner one.
    for name in ["RUSTUP_TOOLCHAIN", "CARGO", "RUSTC", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_TARGET_DIR"] {
        c.env_remove(name);
    }
    if !program.is_empty() {
        c.args(["run", RUST, program]);
    }
    c
}

pub fn done(c: &mut Command) -> Result<(), String> {
    match c.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("{c:?}: {s}")),
        Err(e) => Err(format!("{c:?}: {e}")),
    }
}

pub fn setup(repo: &Path, tools: &Path) -> Result<(), String> {
    println!("tools folder: {}", tools.display());
    std::fs::create_dir_all(tools).map_err(|e| format!("{}: {e}", tools.display()))?;
    fetch(&CWSDPMI, tools)?;
    if cfg!(windows) {
        fetch(&DOSBOX_X, tools)?;
    }
    if library(tools).is_err() {
        println!("Rust {RUST}");
        done(rust(tools, "").args(["toolchain", "install", RUST, "--profile", "minimal", "--component", "rust-src", "--no-self-update"]))?;
    }
    library_for_dos(repo, tools)
}

/// Brings our copy of std's sources up to date. Files that are right already stay untouched.
pub fn library_for_dos(repo: &Path, tools: &Path) -> Result<(), String> {
    println!("std for DOS: {}", stdsrc::prepare(&repo.join("std-overlay"), &library(tools)?, tools)?.display());
    Ok(())
}

/// The library sources of the pinned Rust.
fn library(tools: &Path) -> Result<PathBuf, String> {
    let o = rust(tools, "rustc").args(["--print", "sysroot"]).output().map_err(|e| format!("rustup: {e}. Install it from https://rustup.rs"))?;
    let path = PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()).join("lib/rustlib/src/rust/library");
    if o.status.success() && path.join("std/src/lib.rs").exists() { Ok(path) } else { Err(format!("Rust {RUST} with rust-src is not installed")) }
}

fn fetch(d: &Download, tools: &Path) -> Result<(), String> {
    let (zip, folder) = (tools.join("dl").join(d.name).with_extension("zip"), tools.join("emu").join(d.name));
    let mark = folder.join(".complete");
    if std::fs::read_to_string(&mark).is_ok_and(|s| s == d.sha256) {
        return Ok(());
    }
    std::fs::create_dir_all(tools.join("dl")).map_err(|e| e.to_string())?;
    let right = |p: &Path| std::fs::read(p).is_ok_and(|b| Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect::<String>() == d.sha256);
    if !right(&zip) {
        let got = d.from.iter().any(|url| {
            println!("{url}");
            let curl = Command::new("curl").args(["--fail", "--location", "--silent", "--show-error", "--output"]).arg(&zip).arg(url).status();
            curl.is_ok_and(|s| s.success()) && right(&zip)
        });
        if !got {
            return Err(format!("{}: no address delivered the file with checksum {}", d.name, d.sha256));
        }
    }
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", zip.display());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&zip).map_err(|e| err(&e))?).map_err(|e| err(&e))?;
    archive.extract(&folder).map_err(|e| err(&e))?;
    std::fs::write(&mark, d.sha256).map_err(|e| err(&e))
}
