use crate::Report;
use std::time::{Duration, Instant, SystemTime};

pub fn run(r: &mut Report) {
    let mut last = Instant::now();
    let start = last;
    let mut good = true;
    let mut looks = 0u32;
    while start.elapsed() < Duration::from_millis(300) {
        let now = Instant::now();
        good &= now >= last;
        last = now;
        looks += 1;
    }
    r.check("the clock never goes back", good && looks > 100);
    let start = Instant::now();
    std::thread::sleep(Duration::from_millis(120));
    let slept = start.elapsed().as_millis();
    r.check("sleep 120 ms", (120..200).contains(&slept));
    if !(120..200).contains(&slept) {
        println!("     {slept} ms");
    }
    // The calendar clock and the fine clock must agree about a second.
    let (wall, start) = (SystemTime::now(), Instant::now());
    std::thread::sleep(Duration::from_millis(1000));
    let (wall, fine) = (wall.elapsed().unwrap_or_default().as_millis() as i64, start.elapsed().as_millis() as i64);
    r.check("SystemTime agrees with Instant", (wall - fine).abs() < 120);
    r.check("the date is after 1980", SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() > 315_532_800);

    r.check("a panic hook can be set", { let old = std::panic::take_hook(); std::panic::set_hook(old); true });
    let name = std::env::args().next().unwrap_or_default();
    r.check("argument 0 names a program", name.to_uppercase().ends_with(".EXE"));
    r.check("current_exe exists", std::env::current_exe().is_ok_and(|p| p.exists()));
    r.check("PATH or COMSPEC in the environment", std::env::vars().any(|(k, _)| k == "PATH" || k == "COMSPEC" || k == "Path"));
    #[cfg(target_os = "dos")]
    {
        // SAFETY: one thread.
        unsafe { std::env::set_var("RUSTDOS", "yes") };
        r.same("set a variable", std::env::var("RUSTDOS"), Ok("yes".into()));
        r.check("no threads: spawn returns an error", std::thread::Builder::new().spawn(|| ()).is_err());
        r.same("one processor", std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1), 1);
        r.check("no network: an error", std::net::TcpStream::connect("127.0.0.1:80").is_err());
        r.check("no child processes: an error", std::process::Command::new("COMMAND").spawn().is_err());
        r.same("OS name", std::env::consts::OS, "dos");
    }
}
