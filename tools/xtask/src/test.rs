//! Runs the programs of `dist/` in an invisible DOSBox-X and compares what they say and return.
use crate::run::{self, Machine};
use crate::{build, setup};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

struct Case {
    exe: &'static str,
    args: &'static str,
    code: i32,
    /// Has to be in the output.
    says: &'static str,
    banked: bool,
}
const fn case(exe: &'static str, args: &'static str, code: i32, says: &'static str) -> Case {
    Case { exe, args, code, says, banked: false }
}
const CASES: &[Case] = &[
    case("HELLO0", "", 0, "Hello"),
    case("HELLO", "", 0, "Hello"),
    case("SELFTEST", "", 0, " 0 failed"),
    case("SELFTEST", "panic", 101, "panicked"),
    case("SELFTEST", "fault", 134, "CPU fault"),
    case("SELFTEST", "divide", 134, "CPU fault"),
    case("SELFTEST", "overflow", 134, "CPU fault"),
    case("SELFTEST", "exit 7", 7, ""),
    case("DEVICES", "", 0, " 0 failed"),
    Case { banked: true, ..case("DEVICES", "banked", 0, " 0 failed") },
    case("DEMO3D", "frames 10", 0, "frames"),
    case("MODEX", "check", 0, " 0 failed"),
    case("MODEX", "frames 10", 0, "frames"),
    // The emulated machine has no such card.
    case("GLIDE1", "", 2, "No GLIDE2X.OVL"),
    case("BEVY1", "", 0, "turrets left"),
    case("CITY", "frames 5", 0, "frames"),
    case("CITY", "640x480 view 2 frames 5", 0, "frames"),
    case("CITY", "glide frames 5", 0, "No GLIDE2X.OVL"),
    case("CITY", "check", 0, " 0 failed"),
];

fn machine(folder: &str, banked: bool) -> Machine {
    let (cpu, fpu) = match folder {
        "i386" => ("386", false),
        "i486sx" => ("486", false),
        "i486dx" => ("486", true),
        _ => ("pentium", true),
    };
    // The S3 card of DOSBox-X has a linear frame buffer; its `vesa_nolfb` machine has none.
    Machine { cpu: cpu.into(), fpu, memory_mb: 32, card: if banked { "vesa_nolfb" } else { "svga_s3" }.into(), ..Machine::default() }
}

pub fn test(repo: &Path, tools: &Path, only: &[&str]) -> Result<(), String> {
    let jobs: Vec<(&str, &Case)> = build::TARGETS
        .iter()
        .filter(|t| only.is_empty() || only.contains(&t.name) || only.contains(&t.folder))
        .flat_map(|t| CASES.iter().map(|c| (t.folder, c)))
        .collect();
    let (next, bad) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        // One emulator keeps one processor core busy.
        let at_once = std::env::var("RUST_DOS_JOBS").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
        for _ in 0..at_once {
            s.spawn(|| {
                while let Some(&(folder, case)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let name = format!("{folder}/{}.EXE {}", case.exe, case.args);
                    let result = one(repo, tools, folder, case);
                    println!("{} {name}{}", if result.is_ok() { "ok  " } else { "FAIL" }, result.as_ref().map_or("", |time| time));
                    if let Err(e) = result {
                        bad.lock().unwrap().push(format!("{name}: {e}"));
                    }
                }
            });
        }
    });
    let bad = bad.into_inner().unwrap();
    println!("{} passed, {} failed", jobs.len() - bad.len(), bad.len());
    if bad.is_empty() { Ok(()) } else { Err(bad.join("\n")) }
}

fn one(repo: &Path, tools: &Path, folder: &str, case: &Case) -> Result<String, String> {
    let exe = repo.join("dist").join(folder).join(case.exe).with_extension("EXE");
    let words: String = case.args.chars().filter(char::is_ascii_alphanumeric).collect();
    let dir = run::stage(&tools.join("run"), &format!("test-{folder}-{}-{words}", case.exe), &[exe])?;
    let command = format!("{}.EXE {}", case.exe, case.args);
    let o = run::dosbox(&setup::dosbox(tools), &dir, command.trim(), &machine(folder, case.banked), Duration::from_secs(120))?;
    if o.code != Some(case.code) {
        return Err(format!("exit code {:?} instead of {}\n{}", o.code, case.code, o.text));
    }
    if !o.text.to_lowercase().contains(&case.says.to_lowercase()) {
        return Err(format!("does not say {:?}\n{}", case.says, o.text));
    }
    Ok(format!(" ({:.0} s)", o.took.as_secs_f32()))
}
