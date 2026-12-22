#[cfg(target_os = "dos")]
use dos_rt as _;
use std::hint::black_box as b;
fn main() {
    let xs = [1.0f64, 0.5, 1.4426950408889634, -1.5, 2.5, 3.75, 1e10, -0.3];
    macro_rules! t { ($n:literal, $f:expr) => { let f = $f; print!("{}:", $n); for x in xs { print!(" {:x}", f(b(x))); } println!(); } }
    t!("add", |x: f64| (x + b(0.5)).to_bits());
    t!("sub", |x: f64| (x - b(0.7)).to_bits());
    t!("mul", |x: f64| (x * b(1.7)).to_bits());
    t!("div", |x: f64| (x / b(1.7)).to_bits());
    t!("sqrt", |x: f64| x.abs().sqrt().to_bits());
    t!("rem", |x: f64| (x % b(0.7)).to_bits());
    t!("floor", |x: f64| x.floor().to_bits());
    t!("ceil", |x: f64| x.ceil().to_bits());
    t!("round", |x: f64| x.round().to_bits());
    t!("trunc", |x: f64| x.trunc().to_bits());
    t!("rint", |x: f64| x.round_ties_even().to_bits());
    t!("i32", |x: f64| x as i32);
    t!("i64", |x: f64| x as i64);
    t!("u32", |x: f64| x as u32);
    t!("u64", |x: f64| x as u64);
    t!("f32", |x: f64| (x as f32).to_bits());
    t!("fromi32", |x: f64| (b(x as i32) as f64).to_bits());
    t!("fromu64", |x: f64| (b(x.to_bits()) as f64).to_bits());
    t!("fromi64", |x: f64| (b(x.to_bits() as i64) as f64).to_bits());
    t!("max", |x: f64| x.max(b(0.7)).to_bits());
    t!("lt", |x: f64| (x < b(0.7)) as u8 | ((x > b(0.7)) as u8) << 1 | ((x >= b(0.7)) as u8) << 2 | ((x == b(0.5)) as u8) << 3);
    t!("s add", |x: f64| (x as f32 + b(0.5)).to_bits());
    t!("s mul", |x: f64| (x as f32 * b(1.7)).to_bits());
    t!("s div", |x: f64| (x as f32 / b(1.7)).to_bits());
    t!("s sqrt", |x: f64| (x as f32).abs().sqrt().to_bits());
    t!("s floor", |x: f64| (x as f32).floor().to_bits());
    t!("s ceil", |x: f64| (x as f32).ceil().to_bits());
    t!("s trunc", |x: f64| (x as f32).trunc().to_bits());
    t!("s i32", |x: f64| (x as f32) as i32);
    t!("s wide", |x: f64| (b(x as f32) as f64).to_bits());
    t!("s fromu64", |x: f64| (b(x.to_bits()) as f32).to_bits());
    t!("exp", |x: f64| x.exp().to_bits());
}
