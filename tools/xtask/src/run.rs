//! Runs a DOS program in an emulator that nobody can see or hear, with a time limit.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

pub struct Outcome {
    pub text: String,
    /// `None`: the program did not finish in time.
    pub code: Option<i32>,
    pub took: Duration,
}

pub struct Machine {
    /// DOSBox-X `cputype`, for example `486`, `pentium`, `386`.
    pub cpu: String,
    /// `max`, or emulated instructions per millisecond.
    pub cycles: String,
    pub memory_mb: u32,
    pub fpu: bool,
    /// DOSBox-X `machine`.
    pub card: String,
}
impl Default for Machine {
    fn default() -> Self {
        Self { cpu: "pentium".into(), cycles: "max".into(), memory_mb: 64, fpu: true, card: "svga_s3".into() }
    }
}

/// Copies nothing: `dir` becomes drive C: of the emulated machine. Output lands in `OUT.TXT` and `CODE.TXT` there.
pub fn dosbox(dosbox: &Path, dir: &Path, command: &str, machine: &Machine, limit: Duration) -> Result<Outcome, String> {
    let file = |name: &str| dir.join(name);
    for old in ["OUT.TXT", "CODE.TXT", "SCREEN.TXT", "EMULATOR.LOG"] {
        let _ = std::fs::remove_file(file(old));
    }
    let conf = format!(
        "[sdl]\noutput=surface\nfullscreen=false\nautolock=false\nmouse_emulation=never\n\
         [log]\nlogfile={log}\n\
         [dosbox]\nmemsize={mem}\nmachine={card}\ntitle=rust-dos test\nquit warning=false\nshow advanced options=false\n\
         [cpu]\ncore=auto\nfpu={fpu}\ncputype={cpu}\ncycles={cycles}\n\
         [mixer]\nnosound=true\n[sblaster]\nsbtype=none\n[speaker]\npcspeaker=false\ntandy=off\n[midi]\nmpu401=none\nmididevice=none\n\
         [dos]\nlfn=false\nver=7.1\n\
         [autoexec]\n@echo off\nmount c \"{dir}\" > nul\nc:\nset STDERR=OUT\ncall RUN.BAT\nexit\n",
        log = file("EMULATOR.LOG").display(),
        mem = machine.memory_mb,
        fpu = machine.fpu,
        card = machine.card,
        cpu = machine.cpu,
        cycles = machine.cycles,
        dir = dir.display(),
    );
    let write = |name: &str, text: String| std::fs::write(file(name), text).map_err(|e| format!("{name}: {e}"));
    write("DOSBOX.CNF", conf)?;
    // `IF ERRORLEVEL n` means "n or more" and works in every DOS, unlike %ERRORLEVEL%.
    let ladder: String = (0..256).map(|n| format!("if errorlevel {n} set CODE={n}\r\n")).collect();
    write("RUN.BAT", format!("@echo off\r\n{command} > OUT.TXT\r\n{ladder}echo CODE %CODE% > CODE.TXT\r\nif exist SCREEN.EXE SCREEN.EXE > SCREEN.TXT\r\n"))?;
    let mut args: Vec<String> = ["-conf", &file("DOSBOX.CNF").to_string_lossy()].map(String::from).into();
    args.extend(["-fastlaunch", "-nomenu", "-nogui", "-nopromptfolder", "-exit"].map(String::from));
    // Now and then the emulator hangs before it has even opened its log. That says nothing about the program.
    for _ in 0..3 {
        let start = Instant::now();
        let begun = || start.elapsed() < Duration::from_secs(12) || file("EMULATOR.LOG").exists();
        hidden::run(dosbox, &args, limit, &begun)?;
        if file("EMULATOR.LOG").exists() {
            return Ok(collect(dir, start.elapsed()));
        }
    }
    Err("the emulator did not start in three attempts".into())
}

fn collect(dir: &Path, took: Duration) -> Outcome {
    let read = |name: &str| std::fs::read(dir.join(name)).map(|b| String::from_utf8_lossy(&b).replace("\r\n", "\n"));
    Outcome {
        text: read("OUT.TXT").unwrap_or_default(),
        code: read("CODE.TXT").ok().and_then(|t| t.trim().strip_prefix("CODE")?.trim().parse().ok()),
        took,
    }
}

/// A fresh directory with the given files, used as drive C:.
pub fn stage(base: &Path, name: &str, files: &[PathBuf]) -> Result<PathBuf, String> {
    let dir = base.join(name);
    let err = |e: std::io::Error| format!("{}: {e}", dir.display());
    std::fs::create_dir_all(&dir).map_err(err)?;
    for f in files {
        std::fs::copy(f, dir.join(f.file_name().unwrap())).map_err(|e| format!("{}: {e}", f.display()))?;
    }
    Ok(dir)
}

/// Below-normal priority, SDL's dummy drivers, and on Windows a separate desktop that is never shown: even a program
/// that insists on a window cannot put it in front of anybody.
#[cfg(windows)]
mod hidden {
    use super::*;
    use std::ffi::{OsStr, c_void};
    use std::os::windows::ffi::OsStrExt;

    #[repr(C)]
    #[derive(Default)]
    struct StartupInfo {
        cb: u32,
        reserved: usize,
        desktop: usize,
        title: usize,
        geometry: [u32; 7],
        flags: u32,
        show: u16,
        reserved2: u16,
        reserved3: usize,
        std: [usize; 3],
    }
    #[repr(C)]
    #[derive(Default)]
    struct ProcessInfo {
        process: usize,
        thread: usize,
        pid: u32,
        tid: u32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateDesktopW(name: *const u16, device: usize, mode: usize, flags: u32, access: u32, sa: usize) -> usize;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateProcessW(
            app: *const u16, line: *mut u16, pa: usize, ta: usize, inherit: i32, flags: u32, env: *const c_void,
            dir: *const u16, si: *const StartupInfo, pi: *mut ProcessInfo,
        ) -> i32;
        fn WaitForSingleObject(handle: usize, ms: u32) -> u32;
        fn TerminateProcess(handle: usize, code: u32) -> i32;
        fn CloseHandle(handle: usize) -> i32;
    }

    /// Runs until the end, the time limit, or until `begun` says no.
    pub fn run(program: &Path, args: &[String], limit: Duration, begun: &dyn Fn() -> bool) -> Result<(), String> {
        let wide = |s: &OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
        let desktop_name = wide(OsStr::new(&format!("rust-dos-{}", std::process::id())));
        let mut line = format!("\"{}\"", program.display());
        for a in args {
            line += &format!(" \"{a}\"");
        }
        let mut line = wide(OsStr::new(&line));
        let mut env: Vec<u16> = Vec::new();
        for (k, v) in std::env::vars_os().filter(|(k, _)| !k.to_string_lossy().starts_with("SDL_")) {
            env.extend(k.encode_wide().chain([b'=' as u16]).chain(v.encode_wide()).chain([0]));
        }
        for v in ["SDL_VIDEODRIVER=dummy", "SDL_AUDIODRIVER=dummy"] {
            env.extend(v.encode_utf16().chain([0]));
        }
        env.push(0);
        let dir = wide(program.parent().unwrap().as_os_str());
        const GENERIC_ALL: u32 = 0x1000_0000;
        const FLAGS: u32 = 0x0800_0000 | 0x4000 | 0x400; // no console window, below normal, Unicode environment
        // SAFETY: plain Win32 calls with buffers that outlive them.
        unsafe {
            // One for all emulators of this process, because Windows has room for only a few. It goes when we go.
            static DESKTOP: std::sync::Mutex<usize> = std::sync::Mutex::new(0);
            {
                let mut desktop = DESKTOP.lock().unwrap();
                if *desktop == 0 {
                    *desktop = CreateDesktopW(desktop_name.as_ptr(), 0, 0, 0, GENERIC_ALL, 0);
                }
                if *desktop == 0 {
                    return Err("CreateDesktop failed; refusing to start the emulator on the visible desktop".into());
                }
            }
            let si = StartupInfo {
                cb: size_of::<StartupInfo>() as u32,
                desktop: desktop_name.as_ptr() as usize,
                flags: 1, // use `show`, which is 0: hidden
                ..Default::default()
            };
            let mut pi = ProcessInfo::default();
            let ok = CreateProcessW(
                std::ptr::null(), line.as_mut_ptr(), 0, 0, 0, FLAGS, env.as_ptr().cast(), dir.as_ptr(), &si, &mut pi,
            );
            if ok != 0 {
                let start = Instant::now();
                while WaitForSingleObject(pi.process, 500) != 0 {
                    if start.elapsed() > limit || !begun() {
                        TerminateProcess(pi.process, 1);
                        WaitForSingleObject(pi.process, 5000);
                        break;
                    }
                }
                CloseHandle(pi.process);
                CloseHandle(pi.thread);
            }
            if ok == 0 { Err(format!("cannot start {}", program.display())) } else { Ok(()) }
        }
    }
}

#[cfg(not(windows))]
mod hidden {
    use super::*;
    /// Runs until the end, the time limit, or until `begun` says no.
    pub fn run(program: &Path, args: &[String], limit: Duration, begun: &dyn Fn() -> bool) -> Result<(), String> {
        let mut child = Command::new(program)
            .args(args)
            .env("SDL_VIDEODRIVER", "dummy")
            .env("SDL_AUDIODRIVER", "dummy")
            .spawn()
            .map_err(|e| format!("{}: {e}", program.display()))?;
        let start = Instant::now();
        while child.try_wait().map_err(|e| e.to_string())?.is_none() {
            if start.elapsed() > limit || !begun() {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(())
    }
}
#[cfg(windows)]
#[allow(dead_code)]
fn _unused(_: Command) {}
