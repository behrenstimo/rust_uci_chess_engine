#[derive(Copy, Clone, Default)]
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