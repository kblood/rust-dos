//! Everything around the compiler. Start it with `cargo xtask <command>` in the root of the repository.
use xtask::{archive, boot, build, disk, pack, picture, run, setup, test};
use std::path::Path;
use std::time::Duration;

const USAGE: &str = "usage: cargo xtask <command>
  all                      setup, build and test
  setup                    fetch Rust, the DPMI host and the emulator into the tools folder, and make std for DOS
  build [target ...]       all programs into dist/; targets: i586 i486dx i486sx i386
  test [target ...]        run dist/ in the emulator, without a window; RUST_DOS_JOBS=4 runs four at a time
  cargo <target> <words>   cargo build --release <words> for one target, for example: cargo i586-dos --manifest-path my/Cargo.toml
  pack <in.elf> <out.exe>  make a DOS program
  run <file.exe> [words]   run a DOS program in the emulator; RUST_DOS_CPU=486,nofpu,16mb,cycles=20000 picks the machine
  archive <folder> <out> [without <path> ...]
                           one file that dos_rt::archive shows as a folder with long names
  disk <folder> <out.vhd>  a raw hard disk image with these files, for QEMU or MiSTer; it starts by itself if there is a KERNEL.SYS
  boot <job.bat> <out.vhd> [file ...]
                           the image of dist/ with FreeDOS, other work to do, and more files for its root folder
  undisk <image> <folder> [OUT]
                           the files of an image, or only those in its folder OUT
  png <in.bmp> <out.png>   turn a picture the programs wrote into a PNG";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    // tools/xtask/ is two levels down.
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap();
    let tools = setup::tools_dir(repo);
    let result = match args[..] {
        ["all"] => setup::setup(repo, &tools).and_then(|()| build::build(repo, &tools, &[])).and_then(|()| test::test(repo, &tools, &[])),
        ["setup"] => setup::setup(repo, &tools),
        ["build", ref only @ ..] => build::build(repo, &tools, only),
        ["test", ref only @ ..] => test::test(repo, &tools, only),
        ["cargo", target, ref words @ ..] => build::cargo(repo, &tools, target, words),
        ["pack", elf, out] => pack::pack(Path::new(elf), &setup::stub(&tools), Path::new(out)).map(|n| println!("{out}: {n} bytes")),
        ["archive", folder, out] => archive(folder, out, &[]),
        ["archive", folder, out, "without", ref skip @ ..] => archive(folder, out, skip),
        ["disk", folder, out] => disk::image(Path::new(folder), Path::new(out)).map(|n| println!("{out}: {n} bytes")),
        ["boot", job, out, ref with @ ..] => boot::image(repo, &tools, &repo.join("dist"), Some(Path::new(job)), with, Path::new(out)).map(|n| println!("{out}: {n} bytes")),
        ["undisk", image, out] => undisk(image, out, ""),
        ["undisk", image, out, only] => undisk(image, out, only),
        ["png", bmp, png] => picture::to_png(Path::new(bmp), Path::new(png)),
        ["run", exe, ref rest @ ..] => run_one(&tools, Path::new(exe), rest),
        _ => Err(USAGE.into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn undisk(image: &str, out: &str, only: &str) -> Result<(), String> {
    disk::extract(Path::new(image), Path::new(out), only).map(|n| println!("{out}: {n} files"))
}

fn archive(folder: &str, out: &str, skip: &[&str]) -> Result<(), String> {
    archive::pack(Path::new(folder), Path::new(out), skip).map(|(files, bytes)| println!("{out}: {files} files, {bytes} bytes"))
}

fn run_one(tools: &Path, exe: &Path, args: &[&str]) -> Result<(), String> {
    let dir = run::stage(&tools.join("run"), &exe.file_stem().unwrap().to_string_lossy(), &[exe.into()])?;
    let quoted = args.iter().map(|a| if a.contains(' ') { format!(" \"{a}\"") } else { format!(" {a}") });
    let command = exe.file_name().unwrap().to_string_lossy().into_owned() + &quoted.collect::<String>();
    let limit = std::env::var("RUST_DOS_LIMIT").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
    let o = run::dosbox(&setup::dosbox(tools), &dir, &command, &machine()?, Duration::from_secs(limit))?;
    print!("{}", o.text);
    println!("[exit code {:?}, {:.1} s in the emulator]", o.code, o.took.as_secs_f32());
    if o.code.is_none() { Err("the program did not end in time".into()) } else { Ok(()) }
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
        } else if part.starts_with("svga_") || part.starts_with("vesa_") {
            m.card = part.into();
        } else {
            m.cpu = part.into();
        }
    }
    Ok(m)
}
