use crate::movegen::sliders::MagicTables;

pub struct Ctx {
    pub magic: MagicTables,
}

impl Ctx {
    pub fn init() -> Self {
        Self {
            magic: MagicTables::init(),
        }
    }
}