//! Fixed-point numbers: metres in 16.16, directions in 8.24, angles as 65536 to the circle.

use alloc::vec::Vec;

/// Metres, 16.16.
pub type Fx = i32;
/// A direction or a ray, 8.24.
pub type Dir = i32;

pub const ONE: Fx = 1 << 16;
pub const UNIT: Dir = 1 << 24;

pub const fn metres(whole: i32) -> Fx {
    whole << 16
}

/// `a * b / 65536`. One `muls.l` with a 64-bit product, which a real 68060 lacks but Emu68 has.
#[inline]
pub fn mul(a: i32, b: i32) -> i32 {
    ((a as i64 * b as i64) >> 16) as i32
}

/// A length times a direction.
#[inline]
pub fn mul_dir(a: i32, d: Dir) -> i32 {
    ((a as i64 * d as i64) >> 24) as i32
}

/// Reciprocals from a 2 KB table: the DE10-Nano's Cortex-A9 has no divide instruction at all.
pub struct Reciprocals(Vec<u32>);

impl Default for Reciprocals {
    fn default() -> Self {
        // Entry i is 2^61 / (2^31 + i * 2^22), so between 2^29 and 2^30.
        Self((0..=512u64).map(|i| ((1u64 << 61) / ((1 << 31) + (i << 22))) as u32).collect())
    }
}

impl Reciprocals {
    /// `a * 2^shift / b` for `b > 0`, good to about one part in a million, clamped to `i32`.
    #[inline]
    pub fn div(&self, a: i32, b: i32, shift: u32) -> i32 {
        let b = b.max(1) as u32;
        let zeros = b.leading_zeros();
        let x = b << zeros;
        let i = ((x >> 22) & 511) as usize;
        let (r0, r1) = (self.0[i], self.0[i + 1]);
        let r = r0 - (((r0 - r1) as u64 * (x & 0x3F_FFFF) as u64) >> 22) as u32;
        let q = (a as i64 * r as i64) >> (61 - zeros - shift);
        q.clamp(-(i32::MAX as i64), i32::MAX as i64) as i32
    }
}

/// Sines of a quarter circle, worked out at start with whole numbers.
pub struct Sines(Vec<i32>);

impl Default for Sines {
    fn default() -> Self {
        // sin x = x - x^3/6 + x^5/120 - x^7/5040 + x^9/362880, in 4.60 squeezed to 2.30 steps.
        const HALF_PI: i64 = 1_686_629_713; // pi/2 in 2.30
        let q = |a: i64, b: i64| (a * b) >> 30;
        Self(
            (0..=256i64)
                .map(|i| {
                    let x = HALF_PI * i / 256;
                    let xx = q(x, x);
                    let mut sum = (1 << 30) - xx / 72;
                    sum = (1 << 30) - q(xx, sum) / 42;
                    sum = (1 << 30) - q(xx, sum) / 20;
                    sum = (1 << 30) - q(xx, sum) / 6;
                    (q(x, sum) >> 6) as i32
                })
                .collect(),
        )
    }
}

impl Sines {
    pub fn sin(&self, angle: u16) -> Dir {
        let quarter = |a: u32| {
            let (i, part) = ((a >> 6) as usize, (a & 63) as i32);
            let next = self.0[(i + 1).min(256)];
            self.0[i] + (((next - self.0[i]) * part) >> 6)
        };
        let a = angle as u32;
        match a >> 14 {
            0 => quarter(a),
            1 => quarter(0x8000 - a),
            2 => -quarter(a - 0x8000),
            _ => -quarter(0x1_0000 - a),
        }
    }
    pub fn cos(&self, angle: u16) -> Dir {
        self.sin(angle.wrapping_add(0x4000))
    }
}

/// The bits of the IEEE single nearest to `value / 2^shift`, made without a floating-point instruction.
pub fn float_bits(value: i32, shift: i32) -> u32 {
    if value == 0 {
        return 0;
    }
    let sign = (value as u32) & 0x8000_0000;
    let size = value.unsigned_abs();
    let zeros = size.leading_zeros() as i32;
    let whole = size << zeros; // the leading one at bit 31
    let mantissa = (whole >> 8) + ((whole >> 7) & 1); // rounding may carry into the exponent, which is right
    let exponent = 127 + 31 - zeros - shift;
    sign | (((exponent - 1) as u32) << 23).wrapping_add(mantissa)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reciprocals_divide() {
        let r = Reciprocals::default();
        for (a, b, s) in [(ONE, ONE, 16), (metres(500), 3 << 20, 24), (-metres(7), 12345, 8), (1, 1, 16), (metres(3), UNIT / 3, 24)] {
            let exact = ((a as i128) << s) / b as i128;
            let got = r.div(a, b, s) as i128;
            let exact = exact.clamp(-(i32::MAX as i128), i32::MAX as i128);
            assert!((got - exact).abs() <= 2 + exact.abs() / 200_000, "{a}/{b}<<{s}: {got} not {exact}");
        }
    }

    #[test]
    fn sines_are_sines() {
        let t = Sines::default();
        for a in (0..65536u32).step_by(97) {
            let exact = (a as f64 / 65536.0 * core::f64::consts::TAU).sin() * UNIT as f64;
            assert!((t.sin(a as u16) as f64 - exact).abs() < 400.0, "{a}");
        }
        assert_eq!(t.cos(0), UNIT);
    }

    #[test]
    fn floats_are_floats() {
        for v in [1, -1, ONE, -ONE, 12345678, i32::MAX, i32::MIN, 0x00FF_FFFF, 0x01FF_FFFF, 3 << 15] {
            assert_eq!(f32::from_bits(float_bits(v, 16)), (v as f64 / 65536.0) as f32, "{v}");
        }
    }
}
