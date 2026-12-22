mod pack;
mod picture;
mod run;
mod stdsrc;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["pack", elf, stub, out] => pack::pack(Path::new(elf), Path::new(stub), Path::new(out)).map(|n| println!("{out}: {n} bytes")),
        ["std", overlay, original, tools] => stdsrc::prepare(Path::new(overlay), Path::new(original), Path::new(tools)).map(|p| println!("{}", p.display())),
        ["png", bmp, png] => picture::to_png(Path::new(bmp), Path::new(png)),
        ["run", exe, ref rest @ ..] => run_one(Path::new(exe), rest),
        _ => Err("usage: xtask pack|run".into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run_one(exe: &Path, args: &[&str]) -> Result<(), String> {
    let tools = PathBuf::from(std::env::var("RUST_DOS_TOOLS").map_err(|_| "RUST_DOS_TOOLS is not set")?);
    let dir = run::stage(&tools.join("run"), &exe.file_stem().unwrap().to_string_lossy(), &[exe.into()])?;
    let quoted = args.iter().map(|a| if a.contains(' ') { format!(" \"{a}\"") } else { format!(" {a}") });
    let command = exe.file_name().unwrap().to_string_lossy().into_owned() + &quoted.collect::<String>();
    let limit = std::env::var("RUST_DOS_LIMIT").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
    let dosbox = tools.join("emu/dosbox-x/bin/x64/Release SDL2/dosbox-x.exe");
    let o = run::dosbox(&dosbox, &dir, &command, &machine()?, Duration::from_secs(limit))?;
    print!("{}", o.text);
    println!("[exit code {:?}, {:.1} s in the emulator]", o.code, o.took.as_secs_f32());
    Ok(())
}

/// `RUST_DOS_CPU=486,nofpu,16mb,cycles=20000`: any of these, in any order.
fn machine() -> Result<run::Machine, String> {
    let mut m = run::Machine::default();
    for part in std::env::var("RUST_DOS_CPU").unwrap_or_default().split(',').filter(|p| !p.is_empty()) {
        if part == "nofpu" {
            m.fpu = false;
        } else if let Some(mb) = part.strip_suffix("mb") {
            m.memory_mb = mb.parse().map_err(|_| part.to_string())?;
        } else if let Some(cycles) = part.strip_prefix("cycles=") {
            m.cycles = cycles.into();
        } else {
            m.cpu = part.into();
        }
    }
    Ok(m)
}
