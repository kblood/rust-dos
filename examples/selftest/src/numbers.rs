use crate::Report;
use std::hint::black_box as b;

struct Random(u64);
impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}
fn mix(hash: &mut u64, v: u64) {
    *hash = (*hash ^ v).wrapping_mul(0x0000_0100_0000_01B3).rotate_left(23);
}

fn integers() -> u64 {
    let (mut r, mut h) = (Random(0x1234_5678_9ABC_DEF1), 0xCBF2_9CE4_8422_2325);
    for _ in 0..4000 {
        let (x, y) = (r.next(), r.next() >> (r.next() & 63) | 1);
        mix(&mut h, x / y);
        mix(&mut h, x % y);
        mix(&mut h, (x as i64 / (y as i64 | 1)) as u64);
        mix(&mut h, x.wrapping_mul(y));
        mix(&mut h, x << (y & 63) ^ y >> (x & 63));
        mix(&mut h, ((x as i64) >> (y & 63)) as u64);
        mix(&mut h, (x as u32 / (y as u32 | 1)) as u64);
        mix(&mut h, (x as i32 % (y as i32 | 1)) as u64);
        let wide = x as u128 * y as u128;
        mix(&mut h, (wide / (x as u128 + 3)) as u64);
        mix(&mut h, (wide >> 57) as u64);
        mix(&mut h, (x.leading_zeros() + y.trailing_zeros() + (x ^ y).count_ones()) as u64);
        mix(&mut h, x.swap_bytes().reverse_bits());
        mix(&mut h, x.checked_mul(y).unwrap_or(7) ^ (x as i32).saturating_add(y as i32) as u64);
    }
    h
}

/// Exact operations only, where IEEE 754 leaves no choice.
fn floats() -> u64 {
    let (mut r, mut h) = (Random(0xFEDC_BA98_7654_3211), 0xCBF2_9CE4_8422_2325);
    for _ in 0..4000 {
        // Exponents near 1, away from overflow and denormals, where the x87 has a wider range than an `f64`.
        let mut d = || f64::from_bits(r.next() & 0x801F_FFFF_FFFF_FFFF | (0x3E0 + (r.next() & 63)) << 52);
        let (x, y) = (d(), d());
        for v in [x + y, x - y, x * y, x / y, x.abs().sqrt(), x % y, x.floor(), x.ceil(), x.round(), x.trunc(), x.round_ties_even(), -x] {
            mix(&mut h, (v + 0.0).to_bits());
        }
        let (s, t) = (x as f32, y as f32);
        for v in [s + t, s - t, s * t, s / t, s.abs().sqrt(), s.floor(), s.ceil(), s.trunc(), s.fract()] {
            mix(&mut h, (v + 0.0).to_bits() as u64);
        }
        for v in [x as i32 as i64, x as i64, x as u32 as i64, (x * 1e18) as i64, (x * 1e18) as u64 as i64, s as i32 as i64, s as u8 as i64, (x * 1e10) as i32 as i64] {
            mix(&mut h, v as u64);
        }
        let n = r.next();
        mix(&mut h, (n as f64).to_bits() ^ (n as i64 as f64).to_bits() ^ (n as u32 as f64).to_bits());
        mix(&mut h, (n as f32).to_bits() as u64 ^ ((n as i64 as f32).to_bits() as u64) << 32 ^ (n as i32 as f32).to_bits() as u64);
        mix(&mut h, (x < y) as u64 | ((x.max(y) == x) as u64) << 1 | ((s.clamp(-1.0, 1.0) == s) as u64) << 2);
    }
    h
}

pub fn run(r: &mut Report) {
    r.same("52,000 integer operations as on a PC", integers(), 204803822170063774);
    r.same("132,000 float operations as on a PC", floats(), 732877619648959482);

    let near = |got: f64, want: f64| ((got - want) / want).abs() < 4e-15;
    let table: [(&str, f64, f64); 20] = [
        ("sin", b(1.0f64).sin(), 0.8414709848078965),
        ("sin of 100000", b(1e5f64).sin(), 0.035748797972016505),
        ("cos", b(1.0f64).cos(), 0.5403023058681398),
        ("tan", b(1.0f64).tan(), 1.5574077246549023),
        ("asin", b(0.5f64).asin(), 0.5235987755982989),
        ("acos", b(0.5f64).acos(), 1.0471975511965979),
        ("atan", b(2.0f64).atan(), 1.1071487177940904),
        ("atan2", b(1.0f64).atan2(-1.0), 2.356194490192345),
        ("exp", b(1.0f64).exp(), std::f64::consts::E),
        ("exp2", b(0.5f64).exp2(), std::f64::consts::SQRT_2),
        ("exp_m1", b(1e-5f64).exp_m1(), 1.0000050000166668e-5),
        ("ln", b(10.0f64).ln(), std::f64::consts::LN_10),
        ("ln_1p", b(1e-5f64).ln_1p(), 9.999950000333332e-6),
        ("log2", b(10.0f64).log2(), std::f64::consts::LOG2_10),
        ("log10", b(2.0f64).log10(), std::f64::consts::LOG10_2),
        ("powf", b(2.5f64).powf(3.5), 24.705294220065465),
        ("powi", b(1.5f64).powi(9), 38.443359375),
        ("cbrt", b(27.0f64).cbrt(), 3.0),
        ("hypot", b(3.0f64).hypot(4.0), 5.0),
        ("sinh", b(1.0f64).sinh(), 1.1752011936438014),
    ];
    for (name, got, want) in table {
        r.check(&format!("f64 {name}"), near(got, want));
        if !near(got, want) {
            println!("     got {got:?}, want {want:?}");
        }
    }
    // Every f32 function against its f64 sister.
    let mut worst: Vec<(&str, f64)> = Vec::new();
    let pairs: [(&str, fn(f32) -> f32, fn(f64) -> f64); 15] = [
        ("sin", f32::sin, f64::sin),
        ("cos", f32::cos, f64::cos),
        ("tan", f32::tan, f64::tan),
        ("atan", f32::atan, f64::atan),
        ("asin", |x| (x / 40.0).asin(), |x| ((x as f32 / 40.0) as f64).asin()),
        ("acos", |x| (x / 40.0).acos(), |x| ((x as f32 / 40.0) as f64).acos()),
        ("exp", f32::exp, f64::exp),
        ("exp2", f32::exp2, f64::exp2),
        ("ln", |x| x.abs().ln(), |x| x.abs().ln()),
        ("log2", |x| x.abs().log2(), |x| x.abs().log2()),
        ("log10", |x| x.abs().log10(), |x| x.abs().log10()),
        ("sqrt", |x| x.abs().sqrt(), |x| x.abs().sqrt()),
        ("cbrt", f32::cbrt, f64::cbrt),
        ("pow", |x| x.abs().powf(1.7), |x| x.abs().powf(1.7f32 as f64)),
        ("tanh", f32::tanh, f64::tanh),
    ];
    for (name, single, double) in pairs {
        let mut most = 0.0f64;
        for i in 0..200 {
            // The x87 keeps more digits than an `f32` until the value is stored. `black_box` stores it.
            let x = b((i as f32 - 99.7) * 0.31);
            let (got, want) = (single(b(x)) as f64, double(x as f64));
            // Close to a zero of the function the relative error says nothing.
            most = most.max((got - want).abs() / want.abs().max(1e-3));
        }
        worst.push((name, most));
    }
    let bad: Vec<_> = worst.iter().filter(|w| !(w.1 < 5e-7)).collect();
    r.check("15 f32 functions within 5e-7 of f64", bad.is_empty());
    if !bad.is_empty() {
        println!("     {bad:?}");
    }
    r.same("0.1 + 0.2", b(0.1f64) + b(0.2), 0.30000000000000004);
    r.same("print floats", format!("{} {:e} {:.3} {:?} {}", 1.0 / b(3.0f64), 6.02e23f64, 2.0f32.sqrt(), f32::MAX, 1e21f64), "0.3333333333333333 6.02e23 1.414 3.4028235e38 1000000000000000000000".into());
    r.same("read floats", ("5e-324".parse(), "1.7976931348623157e308".parse(), "0.1".parse()), (Ok(5e-324f64), Ok(f64::MAX), Ok(0.1f32)));
    r.same("infinities", (b(1.0f64) / b(0.0), b(0.0f64) / b(0.0) == 0.0, (b(-1.0f64)).sqrt().is_nan()), (f64::INFINITY, false, true));
    r.same("print integers", format!("{:#x} {:08b} {} {}", b(0xDEAD_BEEFu32), b(5u8), b(u128::MAX), b(i64::MIN)), "0xdeadbeef 00000101 340282366920938463463374607431768211455 -9223372036854775808".into());
}
