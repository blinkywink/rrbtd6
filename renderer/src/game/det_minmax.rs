//! Float max / min with the same bits on every platform: Windows' (the game's platform).
//!
//! Rust's f32 / f64 `max` / `min` leave the sign of an equal zero unspecified, and it differs by
//! target: on x86 (MSVC) they return the second argument when neither is NaN and the first isn't
//! greater (max(0, -0) = -0, min(-0, 0) = 0); on aarch64 (`fmaxnm` / `fminnm`) +0 / -0. A zero's
//! sign reaches atan2, divisions and bit-hashed state (the co-op digest), so a Mac and a Windows
//! client could part. `dmax` / `dmin` are Windows' rule everywhere (scratch check fmacheck,
//! 2026-11-29: 30M pairs with zeros, NaNs, infinities and equal values, 0 differences from
//! Windows' std, 234,683 from the Mac's). Integers just use `Ord`, so a `.dmax(` / `.dmin(` call
//! compiles whatever the type.

pub(crate) trait DetMinMax: Sized {
    fn dmax(self, other: Self) -> Self;
    fn dmin(self, other: Self) -> Self;
}

macro_rules! float_minmax {
    ($t:ty) => {
        impl DetMinMax for $t {
            #[inline]
            fn dmax(self, other: $t) -> $t {
                if self.is_nan() {
                    other
                } else if other.is_nan() {
                    self
                } else if self > other {
                    self
                } else {
                    other
                }
            }
            #[inline]
            fn dmin(self, other: $t) -> $t {
                if self.is_nan() {
                    other
                } else if other.is_nan() {
                    self
                } else if self < other {
                    self
                } else {
                    other
                }
            }
        }
    };
}
float_minmax!(f32);
float_minmax!(f64);

macro_rules! ord_minmax {
    ($($t:ty),*) => {$(
        impl DetMinMax for $t {
            #[inline]
            fn dmax(self, other: $t) -> $t { Ord::max(self, other) }
            #[inline]
            fn dmin(self, other: $t) -> $t { Ord::min(self, other) }
        }
    )*};
}
ord_minmax!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);

#[cfg(test)]
mod tests {
    use super::DetMinMax;
    #[test]
    fn windows_rule_for_zeros_and_nans() {
        assert_eq!(0.0f32.dmax(-0.0).to_bits(), (-0.0f32).to_bits());
        assert_eq!((-0.0f32).dmax(0.0).to_bits(), 0.0f32.to_bits());
        assert_eq!((-0.0f32).dmin(0.0).to_bits(), 0.0f32.to_bits());
        assert_eq!(0.0f32.dmin(-0.0).to_bits(), (-0.0f32).to_bits());
        assert_eq!(f32::NAN.dmax(1.0), 1.0);
        assert_eq!(1.0f32.dmax(f32::NAN), 1.0);
        assert_eq!(3u32.dmax(5), 5);
        assert_eq!((-2i64).dmin(4), -2);
    }
}
