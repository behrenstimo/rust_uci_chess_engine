use std::ops::{Add, AddAssign, Mul, Sub, SubAssign};

#[repr(C)]
#[derive(Copy, Clone, Default, PartialEq, Eq, Debug)]
pub struct EvalScore {
    pub mg: i32,
    pub eg: i32,
}

impl EvalScore {
    pub const ZERO: Self = Self {
        mg: 0,
        eg: 0,
    };
}

impl Add for EvalScore {
    type Output = Self;
    #[inline(always)]
    fn add(self, other: Self) -> Self {
        Self { mg: self.mg + other.mg, eg: self.eg + other.eg }
    }
}

impl Sub for EvalScore {
    type Output = Self;
    #[inline(always)]
    fn sub(self, other: Self) -> Self {
        Self { mg: self.mg - other.mg, eg: self.eg - other.eg }
    }
}

impl AddAssign for EvalScore {
    #[inline(always)]
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl SubAssign for EvalScore {
    #[inline(always)]
    fn sub_assign(&mut self, other: Self) {
        *self = *self - other;
    }
}

impl Mul<i32> for EvalScore {
    type Output = Self;
    #[inline(always)]
    fn mul(self, n: i32) -> Self {
        Self { mg: self.mg * n, eg: self.eg * n }
    }
}
