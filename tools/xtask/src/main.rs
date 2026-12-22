mod pack;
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
    let command = [&[exe.file_name().unwrap().to_str().unwrap()], args].concat().join(" ");
    let dosbox = tools.join("emu/dosbox-x/bin/x64/Release SDL2/dosbox-x.exe");
    let o = run::dosbox(&dosbox, &dir, &command, &run::Machine::default(), Duration::from_secs(20))?;
    print!("{}", o.text);
    println!("[exit code {:?}, {:.1} s in the emulator]", o.code, o.took.as_secs_f32());
    Ok(())
}
