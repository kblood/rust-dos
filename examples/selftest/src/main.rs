//! Checks the Rust standard library on the machine it runs on. Prints one line per check and returns 0 only when all
//! of them passed. `SELFTEST time [FILE]` also measures the machine. `SELFTEST panic`, `fault`, `divide`, `overflow` and `exit N` show how a program ends.
#[cfg(target_os = "dos")]
use dos_rt as _;

#[cfg(target_os = "dos")]
mod archive;
mod files;
mod language;
mod numbers;
#[cfg(target_os = "dos")]
mod speed;
mod system;

pub struct Report {
    passed: u32,
    failed: u32,
}
impl Report {
    pub fn check(&mut self, name: &str, good: bool) {
        println!("{} {name}", if good { "ok  " } else { "FAIL" });
        *(if good { &mut self.passed } else { &mut self.failed }) += 1;
    }
    #[track_caller]
    pub fn same<T: PartialEq + std::fmt::Debug>(&mut self, name: &str, got: T, want: T) {
        let good = got == want;
        self.check(name, good);
        if !good {
            println!("     got {got:?}, want {want:?} (line {})", std::panic::Location::caller().line());
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("panic") => panic!("asked to"),
        Some("fault") => {
            println!("before the fault");
            // SAFETY: none, on purpose.
            unsafe { std::hint::black_box(0xF000_0000usize as *mut u32).write_volatile(1) }
        }
        Some("divide") => {
            // SAFETY: a CPU exception on purpose; Rust's own division would panic first.
            #[cfg(target_arch = "x86")]
            unsafe {
                std::arch::asm!("div {0:e}", in(reg) 0, inout("eax") 1 => _, inout("edx") 0 => _)
            }
        }
        Some("overflow") => println!("{}", deep(1)),
        Some("exit") => std::process::exit(args[1].parse().unwrap()),
        Some("args") => println!("{:?}", &args[1..]),
        _ => {}
    }
    let time = args.first().is_some_and(|a| a == "time");
    if !args.is_empty() && !time {
        return;
    }
    let mut r = Report { passed: 0, failed: 0 };
    let start = std::time::Instant::now();
    numbers::run(&mut r);
    language::run(&mut r);
    system::run(&mut r);
    files::run(&mut r);
    #[cfg(target_os = "dos")]
    archive::run(&mut r);
    #[cfg(target_os = "dos")]
    if time {
        let checks = (r.passed, r.failed, start.elapsed());
        speed::run(&mut r, checks, args.get(1));
    }
    println!("{} passed, {} failed, {} ms", r.passed, r.failed, start.elapsed().as_millis());
    std::process::exit(if r.failed == 0 { 0 } else { 1 });
}

fn deep(n: u32) -> u32 {
    let a = std::hint::black_box([n; 1000]);
    if n == 0 { 0 } else { deep(n + 1) + a[(n % 1000) as usize] }
}
